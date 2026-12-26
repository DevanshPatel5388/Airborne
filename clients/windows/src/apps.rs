//! `open "name"`, the part without a Windows call: what a name may mean and
//! which installed app it is. Only apps in the Start menu's list, the user's
//! own folders and web links are ever opened: never a path, a command line, a
//! script or another kind of link.

use airborne_client_core::hide::{hide, protected};

/// A folder of the user's, by the names people use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    Home,
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Screenshots,
    Music,
    Videos,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    Folder(Folder),
    Link(String),
    App(String),
}

pub const NOT_FOUND: &str = "open_not_found";
pub const BAD_LINK: &str = "open_invalid_url";
/// Same words as the client's own refusal for bank and password windows.
pub const PROTECTED: &str = airborne_client_core::session::PROTECTED;

/// What `name` asks for, or why it is refused.
pub fn wanted(name: &str) -> Result<Wanted, String> {
    let name = name.trim();
    let lower = name.to_lowercase();
    if lower.contains("://") || lower.starts_with("mailto:") {
        return link(name).map(Wanted::Link);
    }
    let short = lower.strip_prefix("my ").unwrap_or(&lower);
    let short = short.strip_suffix(" folder").unwrap_or(short);
    let folder = match short {
        "home" | "user folder" | "file explorer" | "explorer" | "files" => Folder::Home,
        "desktop" => Folder::Desktop,
        "documents" => Folder::Documents,
        "downloads" | "download" => Folder::Downloads,
        "pictures" | "photos folder" => Folder::Pictures,
        "screenshots" => Folder::Screenshots,
        "music" => Folder::Music,
        "videos" | "movies" => Folder::Videos,
        _ => {
            if name.is_empty() || name.contains(['\\', '/', ':', '%', '"', '|', '<', '>', '*', '?']) {
                return Err(NOT_FOUND.into());
            }
            return Ok(Wanted::App(lower.trim_end_matches(".exe").trim().to_string()));
        }
    };
    Ok(Wanted::Folder(folder))
}

/// A plain web address, with nothing private in it.
fn link(url: &str) -> Result<String, String> {
    let lower = url.to_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .ok_or(BAD_LINK)?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let clean = url
        .chars()
        .all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '<' | '>' | '\\' | '^' | '`'));
    if host.is_empty() || host.contains('@') || !clean || url.len() > 2048 {
        return Err(BAD_LINK.into());
    }
    if protected("", "", url) {
        return Err(PROTECTED.into());
    }
    if hide(url) != url {
        return Err("open_private: the link carries private data".into());
    }
    Ok(url.to_string())
}

/// One entry of the Start menu's list of apps.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Installed {
    pub name: String,
    /// Its AppUserModelID: `shell:AppsFolder\<id>` starts it.
    pub id: String,
    /// The program a desktop app's entry points at.
    pub exe: Option<String>,
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '+' && c != '#')
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// File name without folder and `.exe`, lower case.
pub fn stem(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase();
    file.strip_suffix(".exe").map(str::to_string).unwrap_or(file)
}

/// Entries that are not an app to work in.
fn skipped(a: &Installed) -> bool {
    let w = words(&a.name);
    let link = a.exe.as_deref().is_some_and(|e| {
        let e = e.to_lowercase();
        !e.ends_with(".exe") || e.starts_with("http")
    });
    link || w.iter().any(|w| {
        matches!(
            w.as_str(),
            "uninstall" | "uninstaller" | "remove" | "readme" | "release"
        )
    })
}

/// The app `name` means: its exact name, its program's name, else the one
/// whose name holds all the words ("chrome", "excel", "vs code"). The
/// shortest wins, so "word" is Word and not "WordPad Viewer".
pub fn pick<'a>(apps: &'a [Installed], name: &str) -> Option<&'a Installed> {
    let name = name.trim().to_lowercase();
    let asked = match name.as_str() {
        "vs code" | "vscode" => "visual studio code".to_string(),
        "browser" | "" => return None,
        _ => name.clone(),
    };
    let ok = || apps.iter().filter(|a| !skipped(a));
    if let Some(a) = ok().find(|a| a.name.to_lowercase() == asked) {
        return Some(a);
    }
    if let Some(a) = ok().find(|a| a.exe.as_deref().is_some_and(|e| stem(e) == asked)) {
        return Some(a);
    }
    let want = words(&asked);
    if want.is_empty() {
        return None;
    }
    ok().filter(|a| {
        let have = words(&a.name);
        want.iter().all(|w| have.contains(w))
    })
    .min_by_key(|a| a.name.chars().count())
}

/// Does a window's program belong to that app? A desktop app by its file, a
/// Store app by its package folder (`WindowsApps\<name>_<version>_...`).
pub fn owns(app: &Installed, image: &str) -> bool {
    if let Some(exe) = &app.exe {
        return stem(exe) == stem(image);
    }
    let Some((family, _)) = app.id.split_once('!') else {
        return false;
    };
    let package = family.rsplit_once('_').map_or(family, |(n, _)| n).to_lowercase();
    let image = image.to_lowercase();
    !package.is_empty()
        && image
            .split(['\\', '/'])
            .any(|part| part.strip_prefix(package.as_str()).is_some_and(|r| r.starts_with('_')))
}

/// A bank, wallet or password manager: not opened either.
pub fn refused(app: &Installed) -> bool {
    protected(&app.name, app.exe.as_deref().unwrap_or(""), "")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, exe: &str) -> Installed {
        Installed {
            name: name.into(),
            id: name.into(),
            exe: (!exe.is_empty()).then(|| exe.into()),
        }
    }

    #[test]
    fn names_are_folders_links_or_apps_and_never_paths_or_commands() {
        assert_eq!(wanted("Downloads"), Ok(Wanted::Folder(Folder::Downloads)));
        assert_eq!(wanted("my documents folder"), Ok(Wanted::Folder(Folder::Documents)));
        assert_eq!(wanted("Notepad.exe"), Ok(Wanted::App("notepad".into())));
        assert_eq!(
            wanted("https://example.com/a?b=1"),
            Ok(Wanted::Link("https://example.com/a?b=1".into()))
        );
        for bad in [
            "C:\\Windows\\System32\\cmd.exe",
            "\\\\server\\share",
            "cmd /c del x",
            "%COMSPEC%",
            "shell:startup",
            "",
        ] {
            assert_eq!(wanted(bad), Err(NOT_FOUND.into()), "{bad}");
        }
        for bad in [
            "file:///C:/x",
            "javascript://x",
            "https://user@example.com/",
            "https://",
            "ms-settings://x",
            "mailto:user@example.com",
            "https://a.test/ x",
        ] {
            assert_eq!(wanted(bad), Err(BAD_LINK.into()), "{bad}");
        }
        assert!(
            wanted("https://a.test/?q=4111111111111111")
                .unwrap_err()
                .starts_with("open_private")
        );
    }

    #[test]
    fn finds_the_app_people_mean() {
        let apps = [
            app("Uninstall Zoom", "C:\\z\\unins000.exe"),
            app("Zoom Workplace", "C:\\z\\Zoom.exe"),
            app("Google Chrome", "C:\\g\\chrome.exe"),
            app("Chrome Remote Desktop", "C:\\g\\crd.exe"),
            app("Word", "C:\\o\\WINWORD.EXE"),
            app("WordPad Viewer", "C:\\o\\wpv.exe"),
            app("Visual Studio Code", "C:\\v\\Code.exe"),
            app("Excel help", "https://example.com"),
        ];
        let name = |n: &str| pick(&apps, n).map(|a| a.name.as_str());
        assert_eq!(name("chrome"), Some("Google Chrome"));
        assert_eq!(name("Word"), Some("Word"));
        assert_eq!(name("vs code"), Some("Visual Studio Code"));
        assert_eq!(name("zoom"), Some("Zoom Workplace"));
        assert_eq!(name("excel"), None, "a web page is not an app");
        assert_eq!(name("paint"), None);
    }

    #[test]
    fn a_store_app_is_known_by_its_package() {
        let calc = Installed {
            name: "Calculator".into(),
            id: "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".into(),
            exe: None,
        };
        let path =
            "C:\\Program Files\\WindowsApps\\Microsoft.WindowsCalculator_11.2_x64__8wekyb3d8bbwe\\CalculatorApp.exe";
        assert!(owns(&calc, path));
        assert!(!owns(
            &calc,
            "C:\\Program Files\\WindowsApps\\Microsoft.WindowsCalculatorPlus_1_x64__x\\a.exe"
        ));
        assert!(owns(
            &app("Google Chrome", "C:\\g\\chrome.exe"),
            "D:\\other\\Chrome.exe"
        ));
    }
}
