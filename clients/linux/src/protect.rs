//! Windows the client neither shows nor acts in on X11: the shared rules
//! (`hide::protected`: bank, payment, tax, wallet and password apps) on the
//! window's title, WM_CLASS and program, plus the password stores and system
//! password prompts of Linux desktops. A browser's address is not known here,
//! so a bank's page counts only by its title.
//!
//! On Wayland no client can ask which window is in front or what is where, so
//! none of this applies there.

use airborne_client_core::hide;
use airborne_client_core::mask::{self, Box4};

use crate::windows::X11Window;

/// Password stores the shared rules do not name.
const STORES: [&str; 7] = [
    "seahorse",
    "kwalletmanager",
    "kwalletmanager5",
    "kwalletmanager6",
    "keepass2",
    "qtpass",
    "secrets",
];

/// Programs that ask for a system or keyring password. polkit agents,
/// pinentry and the askpass programs go by part of the name (`is_prompt`).
const PROMPTS: [&str; 7] = [
    "gcr-prompter",
    "kwalletd5",
    "kwalletd6",
    "ksecretd",
    "kdesu",
    "gksu",
    "lxqt-sudo",
];

/// A window that asks for a system password: a polkit agent, a keyring or
/// ssh prompt.
fn is_prompt(w: &X11Window) -> bool {
    parts(w).any(|n| {
        n.contains("polkit")
            || n.contains("policykit")
            || n.contains("askpass")
            || n.starts_with("pinentry")
            || PROMPTS.contains(&n.as_str())
    })
}

/// WM_CLASS and program names, whole and by part: "org.keepassxc.KeePassXC"
/// is also "keepassxc".
fn parts(w: &X11Window) -> impl Iterator<Item = String> + '_ {
    w.names
        .iter()
        .flat_map(|n| std::iter::once(n.as_str()).chain(n.split('.')))
        .map(|n| n.trim().to_lowercase())
}

pub fn is_protected(w: &X11Window) -> bool {
    hide::protected(&w.title, "", "")
        || is_prompt(w)
        || parts(w).any(|n| STORES.contains(&n.as_str()) || hide::protected("", &n, ""))
}

/// Boxes over what shows of the protected windows; `windows` bottom to top.
pub fn boxes(windows: &[X11Window]) -> Vec<Box4> {
    let mut out = Vec::new();
    for (i, w) in windows.iter().enumerate() {
        if w.shows() && is_protected(w) {
            let covers: Vec<Box4> = windows[i + 1..]
                .iter()
                .filter(|c| c.shows() && c.solid)
                .map(|c| c.rect.map(i64::from))
                .collect();
            out.extend(mask::visible(w.outer.map(i64::from), &covers));
        }
    }
    out
}

/// Keys and typing: the active window, or any system password prompt that
/// shows, because those take the keyboard without being the active window.
pub fn in_front(windows: &[X11Window], active: Option<u32>) -> bool {
    windows
        .iter()
        .filter(|w| w.shows())
        .any(|w| is_prompt(w) || active.is_some_and(|a| a == w.id || a == w.frame) && is_protected(w))
}

/// The pointer: the topmost window at a point; one that may be see-through
/// does not hide what is behind it.
pub fn at_point(windows: &[X11Window], [x, y]: [f64; 2]) -> bool {
    for w in windows.iter().rev().filter(|w| w.shows()) {
        let r = w.outer.map(f64::from);
        if x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3] {
            if is_protected(w) {
                return true;
            }
            if w.solid {
                return false;
            }
        }
    }
    false
}

/// Any window of this app.
pub fn is_app(windows: &[X11Window], pid: u32) -> bool {
    windows.iter().any(|w| w.pid == Some(pid) && is_protected(w))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::windows::tests::win;

    fn named(id: u32, title: &str, names: &[&str], rect: [i32; 4]) -> X11Window {
        X11Window {
            title: title.into(),
            names: names.iter().map(|n| n.to_string()).collect(),
            ..win(id, Some(id), rect)
        }
    }

    #[test]
    fn password_apps_prompts_and_banks_are_protected() {
        let r = [0, 0, 10, 10];
        for (title, name) in [
            ("Vault", "KeePassXC"),
            ("x.kdbx", "org.keepassxc.KeePassXC"),
            ("", "com.bitwarden.desktop"),
            ("", "1password"),
            ("Passwords and Keys", "org.gnome.seahorse.Application"),
            ("Authenticate", "polkit-gnome-authentication-agent-1"),
            ("", "lxqt-policykit-agent"),
            ("", "pinentry-gtk-2"),
            ("", "Gcr-prompter"),
            ("OpenSSH", "ssh-askpass"),
            ("", "kwalletd6"),
            ("Royal Bank - Mozilla Firefox", "firefox"),
        ] {
            assert!(is_protected(&named(1, title, &[name], r)), "{title:?} {name}");
        }
        for (title, name) in [
            ("Burbank weather - Mozilla Firefox", "firefox"),
            ("notes.txt", "org.gnome.TextEditor"),
            ("~", "gnome-terminal-server"),
            ("", ""),
        ] {
            assert!(!is_protected(&named(1, title, &[name], r)), "{title:?} {name}");
        }
    }

    #[test]
    fn input_is_refused_where_it_would_reach_one() {
        let vault = named(1, "Vault", &["keepassxc"], [100, 100, 200, 100]);
        let editor = named(2, "notes", &["gedit"], [150, 100, 400, 400]);
        let list = [vault.clone(), editor.clone()];
        assert!(at_point(&list, [120.0, 120.0]));
        assert!(!at_point(&list, [160.0, 120.0]), "the editor is on top");
        assert!(!at_point(&list, [900.0, 900.0]));
        let mut glass = editor.clone();
        glass.solid = false;
        assert!(at_point(&[vault.clone(), glass], [160.0, 120.0]));

        assert!(in_front(&list, Some(1)) && in_front(&list, Some(vault.frame)));
        assert!(!in_front(&list, Some(2)) && !in_front(&list, None));
        let prompt = named(3, "", &["pinentry-qt"], [0, 0, 50, 50]);
        assert!(
            in_front(&[editor.clone(), prompt.clone()], Some(2)),
            "it has the keyboard"
        );
        let mut closed = prompt;
        closed.viewable = false;
        assert!(!in_front(&[editor, closed], Some(2)));

        assert!(is_app(&list, 1) && !is_app(&list, 2));
    }

    #[test]
    fn only_what_shows_of_it_is_covered() {
        let vault = named(1, "Vault", &["keepassxc"], [100, 100, 200, 100]);
        let editor = named(2, "notes", &["gedit"], [150, 100, 400, 400]);
        assert_eq!(boxes(&[vault.clone(), editor.clone()]), [[100, 100, 50, 100]]);
        assert_eq!(boxes(&[editor, vault.clone()]), [[100, 100, 200, 100]]);
        let mut hidden = vault;
        hidden.hidden = true;
        assert!(boxes(&[hidden]).is_empty());
    }
}
