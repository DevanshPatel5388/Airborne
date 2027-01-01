//! The words the Mac app uses, for a PC (Disclosure.swift, ModelChoice.swift,
//! CompanionNotice.swift and AppState's step words).

use airborne_client_core::lines::{self, Line};

use crate::data::Settings;

pub struct Provider {
    pub name: &'static str,
    pub vendor: &'static str,
    /// Where its key is kept (Credential Manager) and the variable the brain reads.
    pub key: Option<&'static str>,
    pub model: &'static str,
    pub hint: &'static str,
}

/// Free choices only: the brain refuses paid ones (shield/free.py).
pub const PROVIDERS: [Provider; 4] = [
    Provider {
        name: "Gemini",
        vendor: "gemini",
        key: Some("GEMINI_API_KEY"),
        model: "gemini-3.6-flash",
        hint: "aistudio.google.com/apikey",
    },
    Provider {
        name: "OpenRouter",
        vendor: "openrouter",
        key: Some("OPENROUTER_API_KEY"),
        model: "",
        hint: "openrouter.ai/keys. Use a model whose name ends in :free",
    },
    Provider {
        name: "Local",
        vendor: "ollama",
        key: None,
        model: "qwen3-vl:4b-instruct",
        hint: "Your own Ollama server, on this PC unless you set another address. No key needed",
    },
    Provider {
        name: "Demo",
        vendor: "fake",
        key: None,
        model: "demo",
        hint: "A scripted model for a first look: no key, no network",
    },
];

pub fn provider(name: &str) -> &'static Provider {
    PROVIDERS.iter().find(|p| p.name == name).unwrap_or(&PROVIDERS[3])
}

pub fn list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

pub fn disclosure(s: &Settings) -> String {
    let r = s.recipients();
    let guessed = s.guessed_server();
    let mut out = if r.is_empty() && guessed.is_some() {
        "Airborne reads your screen and the text of the app you are using, while a task runs.".to_string()
    } else if r.is_empty() {
        "Airborne reads your screen and the text of the app you are using on this PC only, while a task runs."
            .to_string()
    } else {
        let voice = if s.speech != "gemini" && !s.live {
            ""
        } else {
            ", your voice"
        };
        format!(
            "Airborne sends your screen{voice} and the text of the app you are using to {}, while a task runs. \
             Passwords, card numbers, codes and bank windows it recognizes are blacked out first.",
            list(&r)
        )
    };
    if let Some(server) = guessed {
        out.push_str(&format!(
            " Your {server} server gets them to plan each step. As far as Airborne can tell, it runs on this PC."
        ));
    }
    if r.iter().any(|c| c == "Google") {
        out.push_str(" On its free plan Google may use what it receives to improve its products.");
    }
    if s.live {
        out.push_str(" While Live is on, your microphone stays open and goes to Google until you turn Live off.");
    }
    if s.agents {
        out.push_str(
            " Other agents on this PC may start tasks and read what those tasks report. They never get your screen.",
        );
    }
    if s.memory {
        out.push_str(
            " Memory is on: your requests also carry a short list of your recent tasks and stated preferences.",
        );
    }
    out
}

/// One line under the header: what goes where.
pub fn sending(s: &Settings, active: bool) -> String {
    let r = s.recipients();
    let what = match (s.private, s.private_app.as_str()) {
        (true, "") => return "Private mode: pick an app to share in Settings".into(),
        (true, app) => format!("only {app}"),
        (false, _) if s.speech != "gemini" && !s.live => "your screen and app text".into(),
        (false, _) => "your screen, voice and app text".into(),
    };
    let sure = if s.guessed_server().is_some() {
        ", as far as Airborne can tell"
    } else {
        ""
    };
    match (r.is_empty(), active) {
        (true, _) => format!("{}{} stays on this PC{sure}", what[..1].to_uppercase(), &what[1..]),
        (false, true) => format!("Sending {what} to {}", list(&r)),
        (false, false) => format!("Shared with {} when you ask: {what}", list(&r)),
    }
}

/// "click 712 116" -> "Clicked".
pub fn step_words(line: &str) -> String {
    let quoted = |s: &str| format!("\"{}\"", airborne_client_core::hide::hide(s));
    if let Ok(l) = lines::parse(line) {
        match l {
            Line::Type { text } | Line::TypeElement { text, .. } => return format!("Typed {}", quoted(&text)),
            Line::Click { .. } => return "Clicked".into(),
            Line::Double { .. } => return "Double-clicked".into(),
            Line::Press { keys } => return format!("Pressed {}", keys.join("+")),
            Line::Scroll { .. } => return "Scrolled".into(),
            Line::Drag { .. } => return "Dragged".into(),
            Line::Move { .. } => return "Moved".into(),
            Line::Wait { ms } => return format!("Waited {ms} ms"),
            Line::PressElement { .. } => return "Pressed".into(),
            Line::FocusElement { .. } => return "Focused".into(),
            Line::Open { target } => return format!("Opened {target}"),
            _ => {}
        }
    }
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = rest.trim().trim_matches('"');
    match verb {
        "say" => format!("Said {}", quoted(rest)),
        "done" if rest.is_empty() => "Done".into(),
        "done" => airborne_client_core::hide::hide(rest),
        "inspect" => "Looked closer".into(),
        "point" => "Pointed".into(),
        _ => airborne_client_core::hide::hide(line),
    }
}

/// A few words for the pill and the whole reason for the panel.
pub fn notice(code: &str, message: &str) -> (String, String) {
    let lower = message.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    let model = if has(&["401", "403", "api key not valid", "invalid api key", "unauthorized"]) {
        Some(("The model refused the key", "Check the key in Settings > Models."))
    } else if has(&["429", "quota", "rate limit", "resource_exhausted", "overloaded"]) {
        Some((
            "The model is busy or out of quota",
            "Wait a minute, or try again tomorrow if today's free quota is used up.",
        ))
    } else if has(&["readtimeout", "timed out", "timeout"]) {
        Some((
            "The model took too long",
            "Try again, or pick a faster model in Settings > Models.",
        ))
    } else if has(&[
        "connecterror",
        "getaddrinfo",
        "name resolution",
        "network",
        "refused to connect",
    ]) {
        Some(("Could not reach the model", "Check your internet connection."))
    } else {
        None
    };
    let short = match code {
        "timeout" => "Took too long, so I stopped",
        "stuck" => "Stuck on the same step, so I stopped",
        "max_turns" => "Ran out of steps before finishing",
        "unverified" => "Done, but I could not confirm it",
        "instant" => "That command did not run",
        "insert" => "Insert did not run",
        "audio" | "audio_busy" | "audio_empty" => "I could not hear that",
        "missing_key" => "The model needs a key",
        _ => model.map_or("That did not work", |m| m.0),
    };
    let mut full = message.trim().to_string();
    if full.is_empty() {
        full = short.into();
    }
    if let Some((_, step)) = model
        && !full.contains(step)
    {
        full = format!("{}. {step}", full.trim_end_matches('.'));
    }
    (short.into(), full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_goes_to_whom() {
        let mut s = Settings::default();
        assert_eq!(sending(&s, true), "Your screen and app text stays on this PC");
        s.pick_provider("Gemini");
        assert_eq!(sending(&s, true), "Sending your screen and app text to Google");
        assert!(disclosure(&s).contains("to Google") && disclosure(&s).contains("improve its products"));
        s.speech = "gemini".into();
        assert!(disclosure(&s).contains("your voice"));
        s.private = true;
        assert!(sending(&s, false).contains("pick an app"));
    }

    #[test]
    fn this_pc_is_a_fact_only_when_the_brain_said_so() {
        let mut s = Settings::default();
        s.pick_provider("Local");
        assert!(sending(&s, true).ends_with("stays on this PC, as far as Airborne can tell"));
        let said = disclosure(&s);
        assert!(
            !said.contains("on this PC only") && said.contains("Your Ollama server gets them"),
            "{said}"
        );
        s.remote_hosts = Some((s.spec(), vec![]));
        assert_eq!(sending(&s, true), "Your screen and app text stays on this PC");
        assert!(disclosure(&s).contains("on this PC only"));
        s.remote_hosts = Some((s.spec(), vec!["gateway.example".into()]));
        assert_eq!(
            sending(&s, true),
            "Sending your screen and app text to your own server at gateway.example"
        );
        let said = disclosure(&s);
        assert!(
            said.contains("to your own server at gateway.example") && !said.contains("this PC"),
            "{said}"
        );
    }

    #[test]
    fn steps_read_like_words() {
        assert_eq!(step_words("click 712 116"), "Clicked");
        assert_eq!(step_words("press ctrl+s"), "Pressed ctrl+s");
        assert_eq!(step_words("type \"Jev\""), "Typed \"Jev\"");
        assert_eq!(step_words("done \"Saved the file\""), "Saved the file");
        assert!(!step_words("type \"Password: Zebra!plum\"").contains("Zebra"));
    }

    #[test]
    fn errors_say_what_to_do() {
        let (short, full) = notice("model", "HTTP 429 from x: Resource exhausted");
        assert_eq!(short, "The model is busy or out of quota");
        assert!(full.contains("free quota"));
        assert_eq!(notice("timeout", "").0, "Took too long, so I stopped");
    }
}
