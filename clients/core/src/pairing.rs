//! The pairing token of a brain the user started by hand. That brain has no
//! owner token from a launcher, so it writes a fresh one to
//! `~/.airborne/pair-PORT.token`, which only the same user can read, and
//! removes it when it exits. A client that finds it uses it for the owner
//! proof (`owner.rs`): a brain that proves it is the user's own, and a program
//! that only holds the port is refused. The token is never printed or logged.

use std::fs::{File, Metadata};
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::transport::loopback_addr;

/// The pairing token for the brain at `url`, when it is on this computer and
/// left one that passes every check. None: the brain stays unverified.
pub fn token(url: &str) -> Option<String> {
    token_in(&home()?, url)
}

/// [`token`] with the home folder given.
pub fn token_in(home: &Path, url: &str) -> Option<String> {
    let port = loopback_addr(url).ok()?.port();
    let dir = home.join(".airborne");
    read(&dir, &dir.join(format!("pair-{port}.token")))
}

/// The home folder as Python's `Path.home()` finds it, because the brain
/// writes the file there.
fn home() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
    if !cfg!(windows) {
        return var("HOME").map(PathBuf::from);
    }
    var("USERPROFILE").map(PathBuf::from).or_else(|| {
        let mut home = var("HOMEDRIVE").unwrap_or_default();
        home.push(var("HOMEPATH")?);
        Some(home.into())
    })
}

fn read(dir: &Path, path: &Path) -> Option<String> {
    let folder = std::fs::symlink_metadata(dir).ok()?;
    let listed = std::fs::symlink_metadata(path).ok()?;
    if !folder.is_dir() || !listed.is_file() || !private(&folder) {
        return None;
    }
    let file = File::open(path).ok()?;
    // What was opened, not what the name pointed to a moment ago.
    let opened = file.metadata().ok()?;
    if !opened.is_file() || !private(&opened) || !same_file(&listed, &opened) {
        return None;
    }
    let mut text = String::new();
    file.take(100).read_to_string(&mut text).ok()?;
    parse(&text)
}

/// Exactly 64 hex digits, and the line end after them.
fn parse(text: &str) -> Option<String> {
    let line = text.strip_suffix('\n').unwrap_or(text);
    let line = line.strip_suffix('\r').unwrap_or(line);
    (line.len() == 64 && line.bytes().all(|b| b.is_ascii_hexdigit())).then(|| line.to_string())
}

/// Owned by `me`, with no permission for the group or others.
#[cfg(any(unix, test))]
fn only_for(me: u32, uid: u32, mode: u32) -> bool {
    uid == me && mode & 0o077 == 0
}

#[cfg(unix)]
fn private(m: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    unsafe extern "C" {
        // POSIX: takes nothing, cannot fail. uid_t is 32 bits on Linux and macOS.
        safe fn geteuid() -> u32;
    }
    only_for(geteuid(), m.uid(), m.mode())
}

/// On Windows the user profile keeps other users out.
#[cfg(not(unix))]
fn private(_: &Metadata) -> bool {
    true
}

#[cfg(unix)]
fn same_file(a: &Metadata, b: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    (a.dev(), a.ino()) == (b.dev(), b.ino())
}

#[cfg(not(unix))]
fn same_file(_: &Metadata, _: &Metadata) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "ws://127.0.0.1:8765/v1/session";

    /// A home folder with a private `.airborne`, as the brain makes it.
    fn home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("airborne-pairing-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".airborne")).unwrap();
        permit(&home.join(".airborne"), 0o700);
        home
    }

    fn permit(_path: &Path, _mode: u32) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(_path, std::fs::Permissions::from_mode(_mode)).unwrap();
        }
    }

    fn write(home: &Path, text: &str) -> PathBuf {
        let path = home.join(".airborne").join("pair-8765.token");
        std::fs::write(&path, text).unwrap();
        permit(&path, 0o600);
        path
    }

    #[test]
    fn a_token_is_found_by_the_port_of_a_brain_on_this_computer() {
        let home = home("found");
        assert_eq!(token_in(&home, URL), None, "no file");
        let token = "0123456789abcdef".repeat(4);
        write(&home, &format!("{token}\n"));
        for url in [URL, "ws://127.0.0.9:8765/v1/session", "ws://[::1]:8765/v1/session"] {
            assert_eq!(token_in(&home, url).as_ref(), Some(&token), "{url}");
        }
        for url in [
            "ws://127.0.0.1:8766/v1/session",
            "ws://10.0.0.2:8765/v1/session",
            "ws://127.0.0.1:8765/other",
        ] {
            assert_eq!(token_in(&home, url), None, "{url}");
        }
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn only_64_hex_digits_are_a_token() {
        let good = "ab".repeat(32);
        for text in [good.clone(), format!("{good}\n"), format!("{good}\r\n")] {
            assert_eq!(parse(&text), Some(good.clone()), "{text:?}");
        }
        for text in [
            String::new(),
            "\n".into(),
            "ab".repeat(31),
            "ab".repeat(33),
            "zz".repeat(32),
            format!(" {good}"),
            format!("{good}\n\n"),
            format!("{good}\n{good}\n"),
        ] {
            assert_eq!(parse(&text), None, "{text:?}");
        }
    }

    #[test]
    fn a_folder_in_the_files_place_is_no_token() {
        let home = home("folder");
        std::fs::create_dir(home.join(".airborne").join("pair-8765.token")).unwrap();
        assert_eq!(token_in(&home, URL), None);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn only_the_user_may_have_access() {
        assert!(only_for(1000, 1000, 0o100_600) && only_for(1000, 1000, 0o040_700));
        assert!(!only_for(1000, 0, 0o100_600), "another user's");
        for mode in [0o640, 0o604, 0o620, 0o601, 0o666] {
            assert!(!only_for(1000, 1000, 0o100_000 | mode), "{mode:o}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn links_and_open_permissions_are_refused() {
        let home = home("unix");
        let path = write(&home, &"ab".repeat(32));
        assert!(token_in(&home, URL).is_some());
        permit(&path, 0o644);
        assert_eq!(token_in(&home, URL), None);
        permit(&path, 0o600);
        permit(&home.join(".airborne"), 0o755);
        assert_eq!(token_in(&home, URL), None, "others can list the folder");
        permit(&home.join(".airborne"), 0o700);
        let real = home.join("elsewhere");
        std::fs::rename(&path, &real).unwrap();
        std::os::unix::fs::symlink(&real, &path).unwrap();
        assert_eq!(token_in(&home, URL), None, "a symlink");
        std::fs::remove_dir_all(&home).unwrap();
    }
}
