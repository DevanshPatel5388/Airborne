//! The windows' page: one self-contained HTML text, no file and no network.

const HTML: &str = include_str!("../ui/index.html");
const CSS: &str = include_str!("../ui/app.css");
const JS: &str = include_str!("../ui/app.js");

/// (name, title, width, height) of each window, as on the Mac.
pub const WINDOWS: [(&str, &str, i32, i32); 4] = [
    ("panel", "Airborne", 360, 480),
    ("settings", "Airborne Settings", 700, 520),
    ("history", "Airborne History", 780, 520),
    ("setup", "Welcome to Airborne", 720, 700),
];

pub fn page(name: &str, nonce: &str) -> String {
    HTML.replace("%NONCE%", nonce)
        .replace("%PAGE%", name)
        .replace("%CSS%", CSS)
        .replace("%JS%", JS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_whole_and_loads_nothing() {
        for (name, ..) in WINDOWS {
            let p = page(name, "n0nce");
            assert!(p.contains(&format!("data-page=\"{name}\"")) && !p.contains("%JS%") && !p.contains("%NONCE%"));
            assert!(p.len() < 1_500_000, "NavigateToString takes 2 MB");
            for bad in [
                "fetch(",
                "XMLHttpRequest",
                "localStorage",
                "src=\"http",
                "href=\"http",
                "eval(",
            ] {
                assert!(!p.contains(bad), "{bad}");
            }
        }
    }
}
