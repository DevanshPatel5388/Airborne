//! Small Windows services: keys in Credential Manager, the registry,
//! clipboard, icons, spoken replies and the free check of a key.

use std::ffi::c_void;

use tiny_skia::Pixmap;
use windows::Foundation::Uri;
use windows::Web::Http::{HttpClient, HttpMethod, HttpRequestMessage};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows::Win32::Media::Speech::{ISpVoice, SPF_ASYNC, SPF_IS_NOT_XML, SPF_PURGEBEFORESPEAK, SpVoice};
use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{CreateIconFromResourceEx, HICON, LR_DEFAULTCOLOR, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use crate::text::Provider;

fn target(account: &str) -> HSTRING {
    HSTRING::from(format!("Airborne/{account}"))
}

pub fn save_key(account: &str, value: &str) -> Result<(), String> {
    let name = target(account);
    let mut blob = value.as_bytes().to_vec();
    let user = HSTRING::from("Airborne");
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_ptr() as *mut u16),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(user.as_ptr() as *mut u16),
        ..Default::default()
    };
    // SAFETY: every pointer in `cred` outlives the call, which copies them.
    let done = unsafe { CredWriteW(&cred, 0) };
    blob.fill(0);
    done.map_err(|e| format!("Windows Credential Manager: {e}"))
}

pub fn read_key(account: &str) -> Option<String> {
    let mut out: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: on success `out` is a credential Windows allocated; it is
    // copied, then freed once.
    unsafe {
        CredReadW(&target(account), CRED_TYPE_GENERIC, None, &mut out).ok()?;
        let c = &*out;
        let text = (!c.CredentialBlob.is_null())
            .then(|| std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec())
            .and_then(|b| String::from_utf8(b).ok());
        CredFree(out as *const c_void);
        text.filter(|t| !t.is_empty())
    }
}

pub fn delete_key(account: &str) {
    // SAFETY: a plain call; a missing entry is fine.
    let _ = unsafe { CredDeleteW(&target(account), CRED_TYPE_GENERIC, None) };
}

pub fn reg_string(key: &str, name: &str) -> Option<String> {
    let mut buf = [0u16; 512];
    let mut size = size_of_val(&buf) as u32;
    // SAFETY: buf and size are valid out parameters of the stated size.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            Some(&mut size),
        )
    };
    r.is_ok().then(|| {
        let n = (size as usize / 2).saturating_sub(1).min(buf.len());
        String::from_utf16_lossy(&buf[..n])
    })
}

/// One of the user's choices in Settings > Personalization > Colors.
fn personal(name: PCWSTR) -> Option<u32> {
    let (mut v, mut size) = (0u32, 4u32);
    // SAFETY: a DWORD out parameter.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            name,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    r.is_ok().then_some(v)
}

pub fn dark() -> bool {
    personal(w!("AppsUseLightTheme")) == Some(0)
}

/// "Transparency effects" is on (contrast themes turn it off too).
pub fn transparency() -> bool {
    personal(w!("EnableTransparency")) != Some(0)
}

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

pub fn start_at_login(on: bool) {
    // SAFETY: the text outlives the call, which copies it.
    unsafe {
        if on && let Ok(exe) = std::env::current_exe() {
            let text: Vec<u16> = format!("\"{}\" --tray\0", exe.display()).encode_utf16().collect();
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                w!("Airborne"),
                REG_SZ.0,
                Some(text.as_ptr() as *const c_void),
                (text.len() * 2) as u32,
            );
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Airborne"));
        }
    }
}

/// allowed | denied | none, for desktop apps.
pub fn mic_access(any: bool) -> &'static str {
    let key = "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone";
    let denied = |k: &str| reg_string(k, "Value").is_some_and(|v| v == "Deny");
    if denied(key) || denied(&format!("{key}\\NonPackaged")) {
        "denied"
    } else if any {
        "allowed"
    } else {
        "none"
    }
}

/// One of the fixed addresses in the model, in the default browser.
pub fn open_url(url: &str) {
    // SAFETY: plain strings that outlive the call.
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL);
    }
}

pub fn copy(owner: HWND, text: &str) {
    let data: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: the block is filled while locked; the clipboard owns it once
    // SetClipboardData succeeds, else it is freed here.
    unsafe {
        if OpenClipboard(Some(owner)).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2) {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
                let _ = GlobalUnlock(h);
            }
            const CF_UNICODETEXT: u32 = 13;
            if p.is_null() || SetClipboardData(CF_UNICODETEXT, Some(HANDLE(h.0))).is_err() {
                let _ = GlobalFree(Some(h));
            }
        }
        let _ = CloseClipboard();
    }
}

pub fn icon(picture: &Pixmap) -> Option<HICON> {
    let png = picture.encode_png().ok()?;
    let size = picture.width() as i32;
    // SAFETY: a PNG icon image (Windows Vista and later), copied by the call.
    unsafe { CreateIconFromResourceEx(&png, true, 0x0003_0000, size, size, LR_DEFAULTCOLOR) }.ok()
}

/// Windows' own voice: nothing leaves this PC.
pub struct Voice(Option<ISpVoice>);

impl Voice {
    pub fn new() -> Voice {
        // SAFETY: COM is initialized on the UI thread.
        Voice(unsafe { CoCreateInstance(&SpVoice, None, CLSCTX_ALL) }.ok())
    }
    pub fn say(&self, text: &str, rate: f64) {
        if let Some(v) = &self.0 {
            let flags = (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0 | SPF_IS_NOT_XML.0) as u32;
            // SAFETY: the text is copied before the asynchronous call returns.
            unsafe {
                let _ = v.SetRate(((rate - 0.5) * 10.0).round() as i32);
                let _ = v.Speak(&HSTRING::from(text), flags, None);
            }
        }
    }
    pub fn hush(&self) {
        self.say("", 0.5);
    }
}

/// Ask the provider whether the key works: a list request, free, with no
/// picture or text of the user's. Ok(false): it was refused.
pub fn key_works(p: &Provider, key: &str) -> Result<bool, String> {
    let go = || -> windows::core::Result<u32> {
        let (url, header, value) = match p.vendor {
            "gemini" => (
                "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1",
                "x-goog-api-key",
                key.to_string(),
            ),
            _ => (
                "https://openrouter.ai/api/v1/key",
                "Authorization",
                format!("Bearer {key}"),
            ),
        };
        let req = HttpRequestMessage::Create(&HttpMethod::Get()?, &Uri::CreateUri(&HSTRING::from(url))?)?;
        req.Headers()?
            .TryAppendWithoutValidation(&HSTRING::from(header), &HSTRING::from(value))?;
        let answer = HttpClient::new()?.SendRequestAsync(&req)?.join()?;
        Ok(answer.StatusCode()?.0 as u32)
    };
    match go() {
        Ok(200..=299 | 429) => Ok(true),
        Ok(400..=403) => Ok(false),
        Ok(n) => Err(format!("{} answered {n}", p.name)),
        Err(e) => Err(format!("could not reach {}: {}", p.name, e.message())),
    }
}

/// "Windows 11 24H2 (26100)", from the registry.
pub fn windows_version() -> String {
    let read = |name: &str| {
        let mut buf = [0u16; 128];
        let mut n = size_of_val(&buf) as u32;
        // SAFETY: the buffer and its size in bytes match; only text is asked for.
        let r = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
                &HSTRING::from(name),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut n),
            )
        };
        r.is_ok().then(|| {
            let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..end])
        })
    };
    let build = read("CurrentBuildNumber").unwrap_or_default();
    // The product name still says 10 on Windows 11.
    let name = match build.parse::<u32>() {
        Ok(22000..) => "Windows 11",
        _ => "Windows 10",
    };
    format!("{name} {} ({build})", read("DisplayVersion").unwrap_or_default())
}
