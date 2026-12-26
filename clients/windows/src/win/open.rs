//! `open "name"` on Windows (what a name may mean: `apps.rs`). A window that
//! is already open is used; else the Start menu's entry starts the app.
//! Background opens behind what the user works in, Drive brings it forward.

use std::time::{Duration, Instant};

use airborne_client_core::backend::{OpenKind, Opened};
use airborne_client_core::privacy::TargetBinding;
use airborne_client_core::protocol::Mode;
use windows::Win32::Foundation::{HWND, PROPERTYKEY};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_Link_TargetParsingPath};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_MOUSE, MOUSEINPUT, SendInput};
use windows::Win32::UI::Shell::{
    ASSOCF_NONE, ASSOCSTR_EXECUTABLE, AssocQueryStringW, BHID_EnumItems, FOLDERID_AppsFolder, FOLDERID_Desktop,
    FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_Screenshots,
    FOLDERID_Videos, IEnumShellItems, IShellItem, IShellItem2, KF_FLAG_DEFAULT, SHGetKnownFolderItem,
    SHGetKnownFolderPath, SIGDN_NORMALDISPLAY, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IsIconic, SW_RESTORE, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow,
};
use windows::core::{GUID, HSTRING, Interface, PWSTR, w};

use super::probe;
use crate::apps::{self, Folder, Installed, Wanted};
use crate::winlist::{self, FOLDER_CLASSES};

/// Slow apps show their first window after several seconds.
const LAUNCH: Duration = Duration::from_secs(15);

/// How long it gets to put its own focus in place.
const FIRST_FOCUS: Duration = Duration::from_millis(250);
/// How long a new app gets to take the front before Background goes on.
const SETTLE: Duration = Duration::from_millis(500);

/// An app that was started and whose window has not shown yet.
pub struct Pending {
    owner: Owner,
    name: String,
    kind: OpenKind,
    mode: Mode,
    until: Instant,
    /// Windows that were there before: a second folder window is the new one.
    before: Vec<isize>,
    /// What the user worked in: Background gives it back when the new app
    /// takes the front, as many do whatever they are asked.
    front: isize,
    shown: Option<Instant>,
}

enum Owner {
    App(Installed),
    Folder,
    Browser(String),
}

fn text(p: PWSTR) -> Option<String> {
    // SAFETY: a string the shell allocated for us, copied and freed once.
    unsafe {
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn property(item: &IShellItem2, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: a plain read of one string property.
    unsafe { item.GetString(key) }
        .ok()
        .and_then(text)
        .filter(|s| !s.is_empty())
}

/// The Start menu's list ("All apps"): desktop and Store apps.
fn installed() -> Vec<Installed> {
    let mut out = Vec::new();
    // SAFETY: COM is initialized on this thread (`win::init`); every out
    // parameter is valid for its call.
    unsafe {
        let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else {
            return out;
        };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else {
            return out;
        };
        loop {
            let mut one = [None];
            if items.Next(&mut one, None).is_err() {
                break;
            }
            let [Some(item)] = one else { break };
            let Some(name) = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(text) else {
                continue;
            };
            let Ok(item) = item.cast::<IShellItem2>() else { continue };
            let Some(id) = property(&item, &PKEY_AppUserModel_ID) else {
                continue;
            };
            out.push(Installed {
                name,
                id,
                exe: property(&item, &PKEY_Link_TargetParsingPath),
            });
        }
    }
    out
}

fn folder_path(f: Folder) -> Result<String, String> {
    let id: GUID = match f {
        Folder::Home => FOLDERID_Profile,
        Folder::Desktop => FOLDERID_Desktop,
        Folder::Documents => FOLDERID_Documents,
        Folder::Downloads => FOLDERID_Downloads,
        Folder::Pictures => FOLDERID_Pictures,
        Folder::Screenshots => FOLDERID_Screenshots,
        Folder::Music => FOLDERID_Music,
        Folder::Videos => FOLDERID_Videos,
    };
    // SAFETY: a known id; the returned string is copied and freed.
    unsafe { SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) }
        .ok()
        .and_then(text)
        .ok_or(apps::NOT_FOUND.into())
}

/// The program that opens web links.
fn browser() -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut n = buf.len() as u32;
    // SAFETY: buf holds n characters; n is updated to the written length.
    let r = unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_EXECUTABLE,
            w!("https"),
            w!("open"),
            Some(PWSTR(buf.as_mut_ptr())),
            &mut n,
        )
    };
    r.is_ok()
        .then(|| String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1).min(buf.len())]))
        .filter(|s| !s.is_empty())
}

fn start(what: &str, mode: Mode) -> Result<(), String> {
    let show = if mode == Mode::Drive {
        SW_SHOWNORMAL
    } else {
        SW_SHOWNOACTIVATE
    };
    // SAFETY: plain strings that outlive the call; no parameters are passed.
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, show) };
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err("open_failed: Windows did not open it".into())
    }
}

/// The topmost window of `owner`, minimized ones included, as (hwnd, app).
fn window_of(owner: &Owner, before: &[isize]) -> Option<(isize, TargetBinding)> {
    let start_time = probe::memo_start_time();
    probe::raw_windows()
        .into_iter()
        .filter(|w| w.visible && !w.cloaked && !w.tool && !winlist::is_shell_window(&w.class))
        .find_map(|w| {
            let (pid, _) = winlist::owner(&w);
            let ours = match owner {
                Owner::Folder => FOLDER_CLASSES.contains(&w.class.as_str()) && !before.contains(&w.hwnd),
                Owner::App(a) => apps::owns(a, &probe::image_path(pid)?),
                Owner::Browser(exe) => apps::stem(exe) == apps::stem(&probe::image_path(pid)?),
            };
            if !ours || pid == std::process::id() || probe::title(w.hwnd).is_empty() {
                return None;
            }
            let start_time = start_time(pid)?;
            Some((w.hwnd, TargetBinding { pid, start_time }))
        })
}

/// Un-minimize it without taking focus; Drive also brings it to the front.
fn show(raw: isize, mode: Mode) {
    let h = probe::hwnd(raw);
    // SAFETY: calls on another program's window; a stale handle only fails.
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(
                h,
                if mode == Mode::Drive {
                    SW_RESTORE
                } else {
                    SW_SHOWNOACTIVATE
                },
            );
        }
    }
    if mode == Mode::Drive {
        bring(h);
    }
}

fn bring(h: HWND) {
    // SAFETY: calls on window handles; stale ones only fail.
    unsafe {
        if GetForegroundWindow() != h {
            let _ = SetForegroundWindow(h);
            if GetForegroundWindow() != h {
                // Windows lets a program change the front window only right
                // after input: an empty mouse event, marked as ours. (A tap
                // of Alt would open the app's menu.)
                let nudge = INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dwExtraInfo: airborne_client_core::safety::EVENT_TAG as usize,
                            ..Default::default()
                        },
                    },
                };
                SendInput(&[nudge], size_of::<INPUT>() as i32);
                let _ = SetForegroundWindow(h);
            }
        }
    }
}

/// Resolve and open. `Err(..)` refuses; a `Pending` window is asked for with
/// [`poll`]. Dry-run only resolves.
pub fn open(name: &str, mode: Mode) -> Result<Result<Opened, Pending>, String> {
    let plan = |kind, name: String| Opened { kind, name, app: None };
    let (owner, kind, label, what) = match apps::wanted(name)? {
        Wanted::Folder(f) => (
            Owner::Folder,
            OpenKind::Folder,
            "File Explorer".to_string(),
            folder_path(f)?,
        ),
        Wanted::Link(url) => {
            let exe = browser().ok_or("open_failed: no browser is set")?;
            (Owner::Browser(exe.clone()), OpenKind::Url, apps::stem(&exe), url)
        }
        Wanted::App(name) => {
            let list = installed();
            let app = apps::pick(&list, &name).ok_or(apps::NOT_FOUND)?.clone();
            if apps::refused(&app) {
                return Err(apps::PROTECTED.into());
            }
            let what = format!("shell:AppsFolder\\{}", app.id);
            (Owner::App(app.clone()), OpenKind::App, app.name.clone(), what)
        }
    };
    if mode.posts_nothing() {
        return Ok(Ok(plan(kind, label)));
    }
    let mut before = Vec::new();
    match &owner {
        // An app that is open is used, not started twice.
        Owner::App(_) => {
            if let Some((h, app)) = window_of(&owner, &[]) {
                show(h, mode);
                let name = probe::app_name(app.pid).unwrap_or(label);
                return Ok(Ok(Opened {
                    app: Some(app),
                    ..plan(kind, name)
                }));
            }
        }
        _ => {
            before = probe::raw_windows().into_iter().map(|w| w.hwnd).collect();
        }
    }
    start(&what, mode)?;
    Ok(Err(Pending {
        owner,
        name: label,
        kind,
        mode,
        until: Instant::now() + LAUNCH,
        before,
        // SAFETY: a plain query.
        front: unsafe { GetForegroundWindow() }.0 as isize,
        shown: None,
    }))
}

/// Has its window shown? None: ask again. Err: it never came.
pub fn poll(p: &mut Pending) -> Option<Result<Opened, String>> {
    // Explorer may reuse a window that shows the folder already.
    let late = Instant::now() + LAUNCH.saturating_sub(Duration::from_secs(4)) > p.until;
    let before: &[isize] = if late { &[] } else { &p.before };
    if let Some((h, app)) = window_of(&p.owner, before) {
        if p.mode == Mode::Background {
            let shown = *p.shown.get_or_insert_with(Instant::now);
            // SAFETY: calls on window handles; stale ones only fail.
            let now = unsafe { GetForegroundWindow() };
            if probe::owner_of(now).0 == app.pid {
                let front = probe::hwnd(p.front);
                if p.front != 0 && now != front {
                    bring(front);
                }
                if shown.elapsed() < FIRST_FOCUS {
                    return None; // its own controls take the focus now
                }
            } else if shown.elapsed() < SETTLE {
                return None; // it may still take the front
            }
        }
        show(h, p.mode);
        return Some(Ok(Opened {
            kind: p.kind,
            name: probe::app_name(app.pid).unwrap_or(p.name.clone()),
            app: Some(app),
        }));
    }
    (Instant::now() > p.until).then(|| Err("open_timeout".into()))
}
