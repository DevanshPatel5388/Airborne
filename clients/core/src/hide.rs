//! Private values in text, by the rules the brain uses
//! (`src/airborne/shield/rules.json`, compiled in). The logic mirrors
//! `src/airborne/shield/text.py`; both sides run the same cases
//! (`shield/cases.json`). Here it finds what to black out in a frame.

use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

#[derive(Deserialize)]
struct Rule {
    kind: String,
    group: usize,
    re: String,
    #[serde(default)]
    check: String,
}

#[derive(Deserialize)]
struct Rules {
    digit_run: String,
    sin_label: String,
    expiry: String,
    iban: String,
    ordinary_code: String,
    patterns: Vec<Rule>,
    not_secret: Vec<String>,
    protected_exe: Vec<String>,
    protected_title: Vec<String>,
    protected_host: Vec<String>,
    secret_field: String,
}

struct Compiled {
    run: Regex,
    sin_label: Regex,
    expiry: Regex,
    iban: Regex,
    ordinary_code: Regex,
    code_tail: Regex,
    patterns: Vec<(String, usize, String, Regex)>,
    secret_field: Regex,
    rules: Rules,
}

static RULES: LazyLock<Compiled> = LazyLock::new(|| {
    let rules: Rules = serde_json::from_str(include_str!("../../../src/airborne/shield/rules.json"))
        .expect("rules.json is checked by the tests");
    let re = |s: &str| Regex::new(s).expect("rules.json is checked by the tests");
    Compiled {
        run: re(&rules.digit_run),
        sin_label: re(&rules.sin_label),
        expiry: re(&rules.expiry),
        iban: re(&rules.iban),
        ordinary_code: re(&rules.ordinary_code),
        code_tail: re(r"(?i)\W*(?:is|:)?\W*$"),
        patterns: rules
            .patterns
            .iter()
            .map(|p| (p.kind.clone(), p.group, p.check.clone(), re(&p.re)))
            .collect(),
        secret_field: re(&rules.secret_field),
        rules,
    }
});

/// One private value: byte offsets into the text, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: String,
}

const NEAR_CARD: usize = 200;
const NEAR_LABEL: usize = 40;

fn luhn(digits: &str) -> bool {
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let v = u32::from(b - b'0');
            if i % 2 == 0 {
                v
            } else if v > 4 {
                v * 2 - 9
            } else {
                v * 2
            }
        })
        .sum();
    sum % 10 == 0
}

/// Length and first digits of the card networks (not the checksum).
fn card_shape(d: &str) -> bool {
    let n = d.len();
    let (d2, d3, d4) = (&d[..2], &d[..3], &d[..4]);
    if d.starts_with('4') {
        return matches!(n, 13 | 16 | 19);
    }
    if d2 == "34" || d2 == "37" {
        return n == 15;
    }
    if ("51"..="55").contains(&d2) || ("2221"..="2720").contains(&d4) {
        return n == 16;
    }
    if matches!(d2, "36" | "38" | "39") || ("300"..="305").contains(&d3) {
        return n == 14;
    }
    (matches!(d2, "35" | "62" | "65") || d4 == "6011" || ("644"..="649").contains(&d3)) && (16..=19).contains(&n)
}

fn iban_ok(text: &str) -> bool {
    let s: String = text.chars().filter(|c| *c != ' ').collect();
    if !(15..=34).contains(&s.len()) || !s.is_ascii() {
        return false;
    }
    let mut rem = 0u32;
    for c in s[4..].chars().chain(s[..4].chars()) {
        let Some(v) = c.to_digit(36) else { return false };
        rem = (rem * if v > 9 { 100 } else { 10 } + v) % 97;
    }
    rem == 1
}

/// The last `chars` characters of `text` before byte `at`.
fn before(text: &str, at: usize, chars: usize) -> &str {
    let start = text[..at].char_indices().rev().nth(chars - 1).map_or(0, |(i, _)| i);
    &text[start..at]
}

fn numbers(text: &str, out: &mut Vec<Span>) {
    let bytes = text.as_bytes();
    for m in RULES.run.find_iter(text) {
        let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
        if m.start() > 0 && digit(m.start() - 1) || digit(m.end()) {
            continue;
        }
        let mut groups: Vec<(usize, usize)> = Vec::new();
        for i in m.range() {
            if digit(i) {
                match groups.last_mut() {
                    Some(g) if g.1 == i => g.1 = i + 1,
                    _ => groups.push((i, i + 1)),
                }
            }
        }
        let mut i = 0;
        while i < groups.len() {
            let mut digits = String::new();
            let mut hit = None;
            for j in i..groups.len() {
                digits.push_str(&text[groups[j].0..groups[j].1]);
                if digits.len() > 19 {
                    break;
                }
                if digits.len() >= 13 && card_shape(&digits) && luhn(&digits) {
                    hit = Some((j, "card"));
                } else if digits.len() == 9 && luhn(&digits) {
                    let split = groups[i..=j].iter().all(|g| g.1 - g.0 == 3);
                    let label = RULES.sin_label.is_match(before(text, groups[i].0, NEAR_LABEL));
                    if label || split && !digits.starts_with(['0', '8']) {
                        hit = Some((j, "sin"));
                    }
                }
            }
            if let Some((j, kind)) = hit {
                out.push(Span {
                    start: groups[i].0,
                    end: groups[j].1,
                    kind: kind.into(),
                });
                i = j + 1;
            } else {
                i += 1;
            }
        }
    }
}

fn passes(check: &str, value: &str, ahead: &str) -> bool {
    let digits = value.chars().filter(|c| c.is_numeric()).count();
    let letters = value.chars().filter(|c| c.is_alphabetic()).count();
    let trim = |s: &'static [char]| value.trim_matches(s);
    match check {
        "mixed" => digits > 0 && letters > 0,
        "bank" => digits >= 3 && !(digits < 5 && ahead.to_lowercase().contains("account")),
        "secret" => {
            let core = trim(&['.', ',', ':', '!', '?', '*', '•', '●']).to_lowercase();
            !RULES.rules.not_secret.contains(&core) && !trim(&['*', '•', '●']).is_empty()
        }
        "strong" => {
            let core = trim(&['.', ',', ':', '!', '?']);
            letters > 0 && core.chars().count() >= 6 && (digits > 0 || core.chars().any(|c| !c.is_alphanumeric()))
        }
        "code" => (4..=8).contains(&digits) && !RULES.ordinary_code.is_match(&RULES.code_tail.replace(ahead, "")),
        _ => true,
    }
}

/// Private values in order, never overlapping.
pub fn spans(text: &str) -> Vec<Span> {
    let mut found = Vec::new();
    numbers(text, &mut found);
    let cards: Vec<(usize, usize)> = found
        .iter()
        .filter(|s| s.kind == "card")
        .map(|s| (s.start, s.end))
        .collect();
    for m in RULES.iban.find_iter(text) {
        // The pattern can take the next capitalized word along.
        let mut s = m.as_str();
        while !s.is_empty() && !iban_ok(s) {
            s = s.rfind(' ').map_or("", |i| &s[..i]);
        }
        if !s.is_empty() {
            found.push(Span {
                start: m.start(),
                end: m.start() + s.len(),
                kind: "iban".into(),
            });
        }
    }
    for m in RULES.expiry.find_iter(text) {
        if cards
            .iter()
            .any(|(a, b)| m.start() + NEAR_CARD >= *a && m.start() <= b + NEAR_CARD)
        {
            found.push(Span {
                start: m.start(),
                end: m.end(),
                kind: "card".into(),
            });
        }
    }
    for (kind, group, check, re) in &RULES.patterns {
        for c in re.captures_iter(text) {
            let (Some(all), Some(v)) = (c.get(0), c.get(*group)) else {
                continue;
            };
            if v.as_str().contains("[hidden: ") || v.as_str().starts_with("[hidden") {
                continue;
            }
            let from = all.start() - before(text, all.start(), 24).len();
            if passes(check, v.as_str(), &text[from..v.start()]) {
                found.push(Span {
                    start: v.start(),
                    end: v.end(),
                    kind: kind.clone(),
                });
            }
        }
    }
    found.sort_by_key(|s| (s.start, usize::MAX - s.end));
    let mut out: Vec<Span> = Vec::new();
    for s in found {
        match out.last_mut() {
            Some(last) if s.start < last.end => last.end = last.end.max(s.end),
            _ => out.push(s),
        }
    }
    out
}

/// `text` with every private value replaced by `[hidden: kind]`.
pub fn hide(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for s in spans(text) {
        out.push_str(&text[at..s.start]);
        out.push_str(&format!("[hidden: {}]", s.kind));
        at = s.end;
    }
    out + &text[at..]
}

/// A form field whose name says it holds something private, also while the
/// page shows a password as plain text.
pub fn secret_field(name: &str) -> bool {
    RULES.secret_field.is_match(name)
}

fn has_word(hay: &str, word: &str) -> bool {
    hay.match_indices(word).any(|(i, _)| {
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        edge(hay[..i].chars().next_back()) && edge(hay[i + word.len()..].chars().next())
    })
}

/// The host of an address as a browser shows it (`www.td.com/x`, with or
/// without `https://`); "" when it is not an address.
fn host(address: &str) -> String {
    let rest = address.trim().split_once("://").map_or(address.trim(), |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("");
    host.to_lowercase().trim_end_matches('.').to_string()
}

/// A bank, payment, tax, wallet or password manager window. Whole words only:
/// "bank" is not in "Burbank".
pub fn protected(title: &str, exe: &str, address: &str) -> bool {
    let r = &RULES.rules;
    let file = exe.rsplit(['\\', '/']).next().unwrap_or(exe).to_lowercase();
    let file = file.strip_suffix(".exe").unwrap_or(&file);
    let title = title.to_lowercase();
    let host = host(address);
    r.protected_exe.iter().any(|e| file == e)
        || r.protected_title.iter().any(|w| has_word(&title, w))
        || r.protected_host
            .iter()
            .any(|h| host == *h || host.strip_suffix(h.as_str()).is_some_and(|p| p.ends_with('.')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Cases {
        hide: Vec<[String; 3]>,
        keep: Vec<String>,
        protected: Vec<[String; 3]>,
        not_protected: Vec<[String; 3]>,
    }

    fn cases() -> Cases {
        serde_json::from_str(include_str!("../../../src/airborne/shield/cases.json")).unwrap()
    }

    #[test]
    fn hides_what_the_brain_hides() {
        for [text, secret, kind] in cases().hide {
            let out = hide(&text);
            assert!(!out.contains(&secret), "{text:?} -> {out:?}");
            assert!(out.contains(&format!("[hidden: {kind}]")), "{text:?} -> {out:?}");
            assert_eq!(hide(&out), out);
        }
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        for text in cases().keep {
            assert_eq!(hide(&text), text);
        }
    }

    #[test]
    fn values_that_are_in_no_fixture_are_hidden_too() {
        // Made here, so rules that only know the fixtures' values fail.
        for i in 0..500u64 {
            let body = format!("4{:014}", i * 7_919_337_113 % 100_000_000_000_000);
            let check = (0..10).find(|c| luhn(&format!("{body}{c}"))).unwrap();
            let card = format!("{body}{check}");
            let spaced = format!("{} {} {} {}", &card[..4], &card[4..8], &card[8..12], &card[12..]);
            for c in [&card, &spaced] {
                assert_eq!(hide(&format!("Card {c} ok")), "Card [hidden: card] ok");
            }
            let otp = 100_000 + i * 1_777 % 900_000;
            assert_eq!(hide(&format!("Your code is {otp}")), "Your code is [hidden: code]");
            assert_eq!(hide(&format!("password: x{otp}q")), "password: [hidden: password]");
        }
    }

    #[test]
    fn protected_windows() {
        for [title, exe, address] in cases().protected {
            assert!(protected(&title, &exe, &address), "{title} {exe} {address}");
        }
        for [title, exe, address] in cases().not_protected {
            assert!(!protected(&title, &exe, &address), "{title} {exe} {address}");
        }
        assert!(!protected("", "chrome.exe", "example.com/?next=td.com"));
    }

    #[test]
    fn odd_text_never_panics() {
        for t in [
            "",
            "é4111 1111 1111 1111é",
            "密码 password: пароль99",
            "••••",
            "\u{1F600} PIN: 1234",
            "4".repeat(60).as_str(),
        ] {
            let _ = hide(t);
        }
    }
}
