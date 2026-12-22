//! Decide which pixels to black out. No Windows calls, so any OS can test it.
//! Masking never resizes, crops or shifts the image.

/// Paint solid black BGRA pixels inside each `[x, y, w, h]` box.
pub fn paint_black(width: u32, height: u32, data: &mut [u8], boxes: &[[i32; 4]]) {
    for box_ in boxes {
        let x0 = box_[0].max(0) as u32;
        let y0 = box_[1].max(0) as u32;
        let x1 = (box_[0] + box_[2]).max(0) as u32;
        let y1 = (box_[1] + box_[3]).max(0) as u32;
        for y in y0..y1.min(height) {
            for x in x0..x1.min(width) {
                let i = ((y * width + x) * 4) as usize;
                if i + 3 < data.len() {
                    data[i] = 0;
                    data[i + 1] = 0;
                    data[i + 2] = 0;
                    data[i + 3] = 255;
                }
            }
        }
    }
}

const APPS: &[&str] = &[
    "1password",
    "bitwarden",
    "keepass",
    "keepassxc",
    "lastpass",
    "dashlane",
    "windows security",
    "credential manager",
    "keychain access",
];

const KEYWORDS: &[&str] = &[
    "password manager",
    "bank",
    "credit union",
    "interac",
    "paypal",
    "wise",
    "wealthsimple",
    "questrade",
    "brokerage",
    "broker",
    "wallet",
    "metamask",
    "ledger live",
    "coinbase",
    "canada revenue",
    "cra-arc",
    "tax portal",
    "irs.gov",
];

/// Whole-word, case-insensitive match. "bank" does not match "Burbank".
pub fn protected(title: &str, exe: &str, address: &str) -> bool {
    let hay = format!("{title} {exe} {address}").to_ascii_lowercase();
    APPS.iter().chain(KEYWORDS.iter()).any(|word| contains_word(&hay, word))
}

fn contains_word(hay: &str, word: &str) -> bool {
    let mut start = 0;
    while let Some(at) = hay[start..].find(word) {
        let index = start + at;
        let before = hay[..index].chars().next_back();
        let after = hay[index + word.len()..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|ch| !ch.is_ascii_alphanumeric());
        if edge(before) && edge(after) {
            return true;
        }
        start = index + word.len();
    }
    false
}

/// Reuse the last boxes when the frame bytes and window layout are unchanged.
#[derive(Default)]
pub struct MaskCache {
    fingerprint: u64,
    boxes: Vec<[i32; 4]>,
}

impl MaskCache {
    pub fn lookup(&self, fingerprint: u64) -> Option<&[[i32; 4]]> {
        (self.fingerprint == fingerprint && fingerprint != 0).then_some(self.boxes.as_slice())
    }

    pub fn store(&mut self, fingerprint: u64, boxes: Vec<[i32; 4]>) {
        self.fingerprint = fingerprint;
        self.boxes = boxes;
    }
}

pub fn fingerprint(data: &[u8], layout: &str) -> u64 {
    let mut hash = 1469598103934665603u64;
    for byte in data.iter().step_by(64).chain(layout.as_bytes()) {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_box_covers_only_its_pixels() {
        let mut data = vec![255u8; 4 * 4 * 4];
        paint_black(4, 4, &mut data, &[[1, 1, 2, 2]]);
        let pixel = |x: usize, y: usize| data[(y * 4 + x) * 4];
        assert_eq!(pixel(0, 0), 255);
        assert_eq!(pixel(1, 1), 0);
        assert_eq!(pixel(2, 2), 0);
        assert_eq!(pixel(3, 3), 255);
    }

    #[test]
    fn protected_words_do_not_match_inside_other_words() {
        assert!(protected("Online bank", "chrome.exe", ""));
        assert!(!protected("Burbank weather", "chrome.exe", ""));
        assert!(protected("Wise transfer", "chrome.exe", "wise.com"));
        assert!(!protected("otherwise fine", "notepad.exe", ""));
    }
}
