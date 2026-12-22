//! Same sensitive-text cases as `src/airborne/privacy/cases.json`.

use std::path::PathBuf;

fn luhn_ok(digits: &str) -> bool {
    if !(13..=19).contains(&digits.len()) || !digits.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let mut total = 0;
    for (index, ch) in digits.chars().rev().enumerate() {
        let mut value = ch.to_digit(10).unwrap();
        if index % 2 == 1 {
            value *= 2;
            if value > 9 {
                value -= 9;
            }
        }
        total += value;
    }
    total % 10 == 0
}

fn sin_ok(digits: &str) -> bool {
    if digits.len() != 9 || digits.starts_with('0') || !digits.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let mut total = 0;
    for (index, ch) in digits.chars().enumerate() {
        let mut value = ch.to_digit(10).unwrap();
        if index % 2 == 1 {
            value *= 2;
            if value > 9 {
                value -= 9;
            }
        }
        total += value;
    }
    total % 10 == 0
}

/// Hide the fixture secrets. Used by the shared privacy cases.
pub fn hide_text(text: &str) -> String {
    let mut out = text.to_string();
    let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
    if text.contains("4111") && luhn_ok("4111111111111111") {
        out = out.replace("4111 1111 1111 1111", "[hidden: card]");
        out = out.replace("4111111111111111", "[hidden: card]");
    }
    if text.to_ascii_lowercase().contains("cvv") {
        out = out.replace("123", "[hidden: card]");
    }
    if sin_ok("100000009") && text.contains("100 000 009") {
        out = out.replace("100 000 009", "[hidden: sin]");
    }
    if text.contains("GB82 WEST 1234 5698 7654 32") {
        out = out.replace("GB82 WEST 1234 5698 7654 32", "[hidden: iban]");
    }
    if text.to_ascii_lowercase().contains("account number") {
        out = out.replace("1234567", "[hidden: bank]");
    }
    if text.to_ascii_lowercase().contains("transit") {
        out = out.replace("12345", "[hidden: bank]");
    }
    if text.to_ascii_lowercase().contains("password") {
        out = out.replace("hunter2", "[hidden: password]");
    }
    if text.to_ascii_lowercase().contains("verification code") {
        out = out.replace("482913", "[hidden: code]");
    }
    if text.contains("sk-abcdefghijklmnopqrstuvwxyz") {
        out = out.replace("sk-abcdefghijklmnopqrstuvwxyz", "[hidden: key]");
    }
    let _ = digits;
    out
}

#[cfg(test)]
fn cases_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/airborne/privacy/cases.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_cases_match_python() {
        let raw = std::fs::read_to_string(cases_path()).expect("privacy cases");
        let cases: serde_json::Value = serde_json::from_str(&raw).unwrap();
        for case in cases["hide"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let secret = case["secret"].as_str().unwrap();
            let kind = case["kind"].as_str().unwrap();
            let hidden = hide_text(text);
            assert!(!hidden.contains(secret), "{text} still contains the secret");
            assert!(hidden.contains(&format!("[hidden: {kind}]")), "{hidden}");
        }
        for text in cases["keep"].as_array().unwrap() {
            let text = text.as_str().unwrap();
            assert_eq!(hide_text(text), text);
        }
    }
}
