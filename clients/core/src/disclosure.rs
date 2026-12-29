//! Which hosted services the brain sends the screen, text or audio to, read
//! from its `session.created` (provider, decider, stt), so the client says it
//! at the start of every run, as the Mac app's disclosure does. A brain can
//! use a company because its key is in the shell it was started from; this
//! line is where the user sees that.
//!
//! Same rule as the app (`Disclosure.recipient`): offline checks, push to
//! talk turned off and speech-to-text on this computer send nothing; a
//! self-hosted server (Ollama, LM Studio, vLLM, Nemotron, OpenAI-compatible)
//! is named only when it is not on this computer: by the hosts the brain
//! reports (`remote_hosts`), or, from an older brain, by the address in this
//! client's own environment, which is a guess and is worded as one. Unlike the
//! app, a vendor this list does not know is named by its own id rather than
//! left out.

use std::net::IpAddr;

use crate::protocol::SessionCreated;

/// Specs that send nothing anywhere, including the speech models the brain
/// runs itself (audio/local_speech.py).
const OFFLINE: &[&str] = &[
    "local",
    "heuristic",
    "none",
    "fake",
    "off",
    "whisper-local",
    "parakeet",
    "canary",
    "whisper",
];

fn company(vendor: &str) -> Option<&'static str> {
    Some(match vendor {
        "openrouter" => "OpenRouter",
        "openai" | "openai-responses" | "openai-realtime" | "realtime" | "openai-decisions" | "decisions"
        | "chatgpt" | "codex" => "OpenAI",
        "anthropic" | "claude" => "Anthropic",
        "gemini" | "google" | "gemini-live" | "gemini-computer-use" => "Google",
        "deepseek" => "DeepSeek",
        "dashscope" | "qwen" | "qwen-omni" => "Alibaba Cloud",
        "vercel" => "Vercel",
        "groq" => "Groq",
        "jev" | "typesafe" => "TypeSafe",
        _ => return None,
    })
}

/// The company behind a routed model id (`google/gemini-3.1-flash-lite`).
fn model_company(model: &str) -> Option<&'static str> {
    let (prefix, _) = model.split_once('/')?;
    Some(match prefix.to_ascii_lowercase().as_str() {
        "google" => "Google",
        "openai" => "OpenAI",
        "anthropic" => "Anthropic",
        "meta-llama" | "meta" => "Meta",
        "mistralai" | "mistral" => "Mistral",
        "qwen" => "Alibaba Cloud",
        "x-ai" | "xai" => "xAI",
        "deepseek" => "DeepSeek",
        "moonshotai" => "Moonshot AI",
        "z-ai" => "Zhipu AI",
        "amazon" => "Amazon",
        "microsoft" => "Microsoft",
        "cohere" => "Cohere",
        _ => return None,
    })
}

fn self_hosted(vendor: &str) -> Option<&'static str> {
    Some(match vendor {
        "ollama" => "Ollama",
        "lmstudio" => "LM Studio",
        "vllm" => "vLLM",
        "nemotron" => "Nemotron",
        "openai-compatible" => "OpenAI-compatible",
        _ => return None,
    })
}

/// The self-hosted server a spec names ("Ollama"), through `structured:`.
pub fn self_hosted_label(spec: &str) -> Option<&'static str> {
    let (vendor, rest) = spec.trim().split_once(':').unwrap_or((spec.trim(), ""));
    let vendor = vendor.trim().to_ascii_lowercase();
    if vendor == "structured" {
        return self_hosted_label(rest);
    }
    self_hosted(&vendor)
}

/// Text from the brain for the terminal: printable ASCII, cut short, so it
/// cannot move the cursor or hide what is printed around it.
pub fn shown(text: &str) -> String {
    text.chars().filter(|c| matches!(c, ' '..='~')).take(100).collect()
}

/// The most `remote_hosts` entries the protocol allows, and the longest one.
const MAX_HOSTS: usize = 8;
const MAX_HOST_LEN: usize = 253;
/// Named for a host that is no hostname: it still means data leaves.
const UNREADABLE_HOST: &str = "your own server at an address Airborne could not read";

/// The brain's `remote_hosts` as recipients. The strings are the brain's, so
/// only hostnames and IP addresses are shown; anything else is dropped but
/// still counts as a server that is not on this computer.
pub fn remote_servers(hosts: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (i, host) in hosts.iter().take(MAX_HOSTS + 1).enumerate() {
        let host = host.to_ascii_lowercase();
        let plain = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_');
        let ok = i < MAX_HOSTS
            && (1..=MAX_HOST_LEN).contains(&host.len())
            && (host.bytes().all(plain) || host.parse::<IpAddr>().is_ok());
        let name = if ok {
            format!("your own server at {host}")
        } else {
            UNREADABLE_HOST.into()
        };
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The `base_url` of a brain that reported `remote_hosts`: servers elsewhere
/// are in that list, so every other self-hosted one is on this computer.
pub fn on_this_computer(_vendor: &str) -> Option<String> {
    Some("localhost".into())
}

/// The host of `url`, without scheme, credentials, port or IPv6 brackets.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit_once('@').map_or(authority, |(_, a)| a);
    if let Some(v6) = authority.strip_prefix('[') {
        return v6.split(']').next().unwrap_or("");
    }
    authority.split(':').next().unwrap_or("")
}

fn is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Who `spec` sends data to; None when it stays on this computer.
/// `base_url`: a self-hosted vendor's address as the brain reads it (None:
/// not known here).
pub fn recipient(spec: &str, base_url: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let spec = spec.trim();
    if spec.is_empty() {
        return None;
    }
    let (vendor, rest) = spec.split_once(':').unwrap_or((spec, ""));
    let vendor = vendor.trim().to_ascii_lowercase();
    let rest = rest.trim();
    if OFFLINE.contains(&vendor.as_str()) {
        return None;
    }
    if vendor == "structured" {
        return recipient(rest, base_url); // structured:<provider spec>
    }
    if (vendor == "jev" || vendor == "typesafe") && rest.to_ascii_lowercase().starts_with("openrouter:") {
        return Some("OpenRouter".into());
    }
    if let Some(label) = self_hosted(&vendor) {
        return match base_url(&vendor).filter(|u| !u.trim().is_empty()) {
            Some(url) if is_loopback(host(url.trim())) => None,
            Some(url) => Some(format!("the {label} server at {}", host(url.trim()))),
            // Ollama, LM Studio, vLLM and Nemotron default to this computer.
            None if vendor != "openai-compatible" => None,
            None => Some(format!("the {label} server set in the brain's config")),
        };
    }
    let Some(company) = company(&vendor) else {
        // Unknown here: say what the brain said.
        let named: String = shown(&vendor).split_whitespace().collect();
        return Some(if named.is_empty() {
            "an unknown service".into()
        } else {
            named
        });
    };
    match model_company(rest) {
        Some(routed) if routed != company => Some(format!("{company} ({routed} model)")),
        _ => Some(company.into()),
    }
}

/// The brain itself, when `brain_url` is not on this computer: the screen
/// goes to that machine before any model sees it.
pub fn brain_recipient(brain_url: &str) -> Option<String> {
    let host = host(brain_url.trim());
    (!host.is_empty() && !is_loopback(host)).then(|| format!("the brain at {host}"))
}

/// `AIRBORNE_<VENDOR>_BASE_URL` from this environment: what a brain
/// started from the same shell reads first.
pub fn env_base_url(vendor: &str) -> Option<String> {
    // Short lines: the public export renames the prefix, and rustfmt must lay
    // this out the same before and after.
    let upper = vendor.to_ascii_uppercase().replace('-', "_");
    let name = format!("AIRBORNE_{upper}_BASE_URL");
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// Who receives what: each hosted service with the brain's jobs that send
/// to it, in the order planner, safety check, speech-to-text. The brain does
/// not say which job uses a remote host, so those come last with no job.
fn recipients_with_jobs(
    created: &SessionCreated,
    base_url: &dyn Fn(&str) -> Option<String>,
) -> Vec<(String, Vec<&'static str>)> {
    let base_url = match created.remote_hosts {
        Some(_) => &on_this_computer,
        None => base_url,
    };
    // A job the brain did not report (an older brain) may leave the computer:
    // it is named as unknown. Speech-to-text the brain keeps here is not a job.
    let stt = if created.voice_local == Some(true) {
        Some(None)
    } else {
        created.stt.as_deref().map(Some)
    };
    let jobs = [
        ("planner", created.provider.as_deref().map(Some)),
        ("safety check", created.decider.as_deref().map(Some)),
        ("speech-to-text", stt),
    ];
    let mut to: Vec<(String, Vec<&'static str>)> = Vec::new();
    for (job, spec) in jobs {
        let name = match spec {
            None => "an unknown service".to_string(),
            Some(spec) => match spec.and_then(|s| recipient(s, base_url)) {
                Some(name) => name,
                None => continue,
            },
        };
        match to.iter_mut().find(|(n, _)| *n == name) {
            Some((_, js)) => js.push(job),
            None => to.push((name, vec![job])),
        }
    }
    let hosts = created.remote_hosts.as_deref().unwrap_or_default();
    to.extend(remote_servers(hosts).into_iter().map(|name| (name, Vec::new())));
    to
}

/// What an older brain left open: it uses a self-hosted server and did not
/// say where that runs, so "on this computer" is only this client's guess.
pub fn unconfirmed(created: &SessionCreated, base_url: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    if created.remote_hosts.is_some() {
        return None;
    }
    let stt = created.stt.as_deref().filter(|_| created.voice_local != Some(true));
    let mut names: Vec<&str> = Vec::new();
    for spec in [created.provider.as_deref(), created.decider.as_deref(), stt]
        .into_iter()
        .flatten()
    {
        if let Some(label) = self_hosted_label(spec)
            && recipient(spec, base_url).is_none()
            && !names.contains(&label)
        {
            names.push(label);
        }
    }
    (!names.is_empty()).then(|| {
        format!(
            "The brain uses {} and did not say on which computer. As far as this client can tell, it is this one.",
            names.join(" and ")
        )
    })
}

/// The hosted services the brain sends to, as the consent step names them.
/// Empty when everything stays on this computer, as far as the brain or
/// (see [`unconfirmed`]) this client can tell.
pub fn recipients(created: &SessionCreated, base_url: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    recipients_with_jobs(created, base_url)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// One line for the start of a run: who receives what.
pub fn line(created: &SessionCreated, base_url: &dyn Fn(&str) -> Option<String>) -> String {
    let to = recipients_with_jobs(created, base_url);
    let unsure = unconfirmed(created, base_url);
    if let (true, Some(note)) = (to.is_empty(), &unsure) {
        return format!("hosted services: none that this client can tell. {note}");
    }
    if to.is_empty() {
        return "hosted services: none, the brain's planner, safety check and speech-to-text stay on this computer"
            .into();
    }
    let parts: Vec<String> = to
        .iter()
        .map(|(n, js)| match js.as_slice() {
            [] => n.clone(),
            js => format!("{n} ({})", js.join(", ")),
        })
        .collect();
    let note = unsure.map(|n| format!(". {n}")).unwrap_or_default();
    format!(
        "hosted services the brain sends screen, text or audio to: {}{note}",
        parts.join("; ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<String> {
        None
    }

    fn created(provider: &str, decider: &str, stt: &str, voice_local: bool) -> SessionCreated {
        SessionCreated {
            session: "s".into(),
            brain: "airborne/0.2".into(),
            provider: Some(provider.into()),
            decider: Some(decider.into()),
            stt: Some(stt.into()),
            voice_local: Some(voice_local),
            remote_hosts: None,
            owner_proof: None,
        }
    }

    #[test]
    fn a_key_in_the_shell_shows_up_as_a_named_company() {
        let c = created(
            "anthropic:claude-sonnet-5",
            "openai:gpt-6-luna",
            "openai:gpt-4o-mini-transcribe",
            false,
        );
        assert_eq!(
            line(&c, &none),
            "hosted services the brain sends screen, text or audio to: Anthropic (planner); \
             OpenAI (safety check, speech-to-text)"
        );
    }

    #[test]
    fn recipients_are_the_companies_the_line_names() {
        let c = created(
            "anthropic:claude-sonnet-5",
            "openai:gpt-6-luna",
            "openai:gpt-4o-mini-transcribe",
            false,
        );
        assert_eq!(recipients(&c, &none), ["Anthropic", "OpenAI"]);
        let local = created("ollama:qwen2.5vl:7b", "local", "off", false);
        assert!(recipients(&local, &none).is_empty());
    }

    #[test]
    fn an_older_brain_that_does_not_say_is_named_as_unknown() {
        let mut old = created("ollama:qwen2.5vl:7b", "local", "", false);
        old.stt = None;
        old.voice_local = None;
        assert_eq!(
            line(&old, &none),
            "hosted services the brain sends screen, text or audio to: an unknown service (speech-to-text). \
             The brain uses Ollama and did not say on which computer. As far as this client can tell, it is this one."
        );
        old.voice_local = Some(true);
        assert!(line(&old, &none).starts_with("hosted services: none"));
    }

    #[test]
    fn offline_jobs_and_local_voice_are_not_named() {
        let mut c = created("ollama:qwen2.5vl:7b", "local", "openai:gpt-4o-mini-transcribe", true);
        c.remote_hosts = Some(vec![]);
        assert_eq!(
            line(&c, &none),
            "hosted services: none, the brain's planner, safety check and speech-to-text stay on this computer"
        );
        let off = created("openrouter:google/gemini-3.1-flash-lite", "local", "off", false);
        assert_eq!(
            line(&off, &none),
            "hosted services the brain sends screen, text or audio to: OpenRouter (Google model) (planner)"
        );
    }

    #[test]
    fn specs_name_their_company_like_the_app() {
        assert_eq!(recipient("openai:gpt-6-luna", &none).as_deref(), Some("OpenAI"));
        assert_eq!(
            recipient("structured:openrouter:google/gemini-2.5-flash", &none).as_deref(),
            Some("OpenRouter (Google model)")
        );
        assert_eq!(
            recipient("jev:openrouter:typesafe/jev-1.14", &none).as_deref(),
            Some("OpenRouter")
        );
        assert_eq!(recipient("jev", &none).as_deref(), Some("TypeSafe"));
        assert_eq!(recipient("groq:whisper-large-v3", &none).as_deref(), Some("Groq"));
        assert_eq!(recipient("whisper-local", &none), None);
        for local in ["parakeet:v3", "canary:180m-flash", "whisper:small", "off"] {
            assert_eq!(recipient(local, &none), None, "{local}");
        }
        assert_eq!(recipient("someco:model", &none).as_deref(), Some("someco"));
    }

    #[test]
    fn self_hosted_servers_are_named_only_off_this_computer() {
        let lan = |_: &str| Some("http://gpu-box.lan:8000/v1".to_string());
        let lo = |_: &str| Some("http://127.0.0.1:11434".to_string());
        let v6 = |_: &str| Some("http://[::1]:8000/v1".to_string());
        assert_eq!(recipient("nemotron", &none), None);
        assert_eq!(recipient("ollama:qwen2.5vl:7b", &lo), None);
        assert_eq!(recipient("vllm:x", &v6), None);
        assert_eq!(
            recipient("nemotron", &lan).as_deref(),
            Some("the Nemotron server at gpu-box.lan")
        );
        assert_eq!(
            recipient("openai-compatible:x", &none).as_deref(),
            Some("the OpenAI-compatible server set in the brain's config")
        );
    }

    #[test]
    fn a_remote_model_server_the_brain_reports_is_a_recipient() {
        // `[base_urls] ollama` in the brain's config: this client's environment
        // knows nothing of it, or says loopback.
        let lo = |_: &str| Some("http://127.0.0.1:11434".to_string());
        let mut c = created("ollama:qwen2.5vl:7b", "local", "off", false);
        c.remote_hosts = Some(vec!["gateway.example".into()]);
        for env in [&none as &dyn Fn(&str) -> Option<String>, &lo] {
            assert_eq!(recipients(&c, env), ["your own server at gateway.example"]);
            assert_eq!(
                line(&c, env),
                "hosted services the brain sends screen, text or audio to: your own server at gateway.example"
            );
        }
        // Next to a company, and the brain's answer replaces the guess here.
        let lan = |_: &str| Some("http://gpu-box.lan:8000/v1".to_string());
        c.decider = Some("openai:gpt-6-luna".into());
        assert_eq!(recipients(&c, &lan), ["OpenAI", "your own server at gateway.example"]);
        c.remote_hosts = Some(vec![]);
        assert_eq!(recipients(&c, &lan), ["OpenAI"]);
    }

    #[test]
    fn an_older_brain_with_a_self_hosted_model_is_not_said_to_stay_here() {
        let mut c = created("structured:ollama:qwen2.5vl:7b", "local", "off", false);
        let said = line(&c, &none);
        assert_eq!(
            said,
            "hosted services: none that this client can tell. The brain uses Ollama and did not say on which \
             computer. As far as this client can tell, it is this one."
        );
        c.decider = Some("openai:gpt-6-luna".into());
        assert!(line(&c, &none).ends_with("it is this one."), "{}", line(&c, &none));
        // Nothing to guess: no self-hosted server, or its address is known.
        assert_eq!(unconfirmed(&created("fake:demo", "local", "off", false), &none), None);
        let lan = |_: &str| Some("http://gpu-box.lan:8000/v1".to_string());
        assert_eq!(unconfirmed(&c, &lan), None);
    }

    #[test]
    fn remote_hosts_are_shown_only_as_hostnames() {
        let hosts = |v: &[&str]| remote_servers(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            hosts(&["GPU-box.lan", "gpu-box.lan", "192.168.1.9", "fd00::9"]),
            [
                "your own server at gpu-box.lan",
                "your own server at 192.168.1.9",
                "your own server at fd00::9"
            ]
        );
        // Not a hostname: never shown, but never taken for "stays here" either.
        let long = "a".repeat(254);
        for bad in [
            "",
            "x\u{1b}[2J",
            "a b",
            "h\u{f6}st",
            "https://x/y",
            "x:80",
            long.as_str(),
        ] {
            assert_eq!(hosts(&[bad]), [UNREADABLE_HOST], "{bad:?}");
        }
        let many: Vec<String> = (0..50).map(|i| format!("h{i}")).collect();
        let shown = remote_servers(&many);
        assert_eq!((shown.len(), shown[8].as_str()), (9, UNREADABLE_HOST));
        assert!(remote_servers(&[]).is_empty());
    }

    #[test]
    fn text_from_the_brain_cannot_carry_terminal_codes() {
        assert_eq!(recipient("evil\u{1b}[2J\nx:model", &none).as_deref(), Some("evil[2jx"));
        assert_eq!(recipient("\u{1b}:m", &none).as_deref(), Some("an unknown service"));
        assert_eq!(shown("a\r\u{1b}[1Ab"), "a[1Ab");
    }

    #[test]
    fn a_brain_on_another_machine_is_a_recipient() {
        assert_eq!(
            brain_recipient("ws://gpu-box.lan:8765/v1/session").as_deref(),
            Some("the brain at gpu-box.lan")
        );
        assert_eq!(brain_recipient("ws://127.0.0.1:8765/v1/session"), None);
        assert_eq!(brain_recipient("ws://[::1]:8765/v1/session"), None);
        assert_eq!(brain_recipient("ws://localhost:8765/v1/session"), None);
    }
}
