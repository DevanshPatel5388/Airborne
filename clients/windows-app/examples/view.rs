//! `cargo run --example view -- DIR`: each window's page with sample state,
//! to look at in any browser.
use airborne_app::model::App;
use airborne_app::worker::Out;
use airborne_app::{data::Store, pages};
use serde_json::json;

fn main() {
    let dir = std::env::args().nth(1).expect("a folder");
    for dark in [false, true] {
        for (name, step) in [
            ("panel", ""),
            ("panel", "busy"),
            ("settings", "general"),
            ("settings", "voice"),
            ("settings", "models"),
            ("settings", "safety"),
            ("settings", "shortcuts"),
            ("settings", "privacy"),
            ("settings", "agents"),
            ("settings", "about"),
            ("panel", "live"),
            ("history", ""),
            ("setup", "agent"),
            ("setup", "share"),
            ("setup", "permissions"),
            ("setup", "voice"),
            ("setup", "practice"),
        ] {
            let mut a = App::load(Store::default(), airborne_app::buddy::Buddy::new((0.0, 0.0), 0.0));
            a.brain = "ready";
            a.dark = dark;
            a.glass = true;
            a.mics = vec!["Microphone Array (Realtek)".into()];
            a.apps = vec!["notepad".into(), "chrome".into()];
            a.mic_access = "allowed";
            a.settings.pick_provider("Gemini");
            if !(name == "setup" && step == "agent") {
                a.keys = vec!["Gemini"];
            }
            if name != "setup" {
                a.settings.accepted = Some(vec!["Google".into()]);
                a.settings.onboarded = true;
            }
            a.settings.speech = "gemini".into();
            a.settings.mode = "background".into();
            a.settings.live = step == "live" || step == "voice";
            a.settings.agents = step == "agents";
            a.live = step == "live";
            a.notes = [(
                "outlook".to_string(),
                vec!["Sign emails with \u{201c}Best, Devansh\u{201d}".to_string()],
            )]
            .into();
            a.mcp = "{\n  \"mcpServers\": { \"airborne\": { \"command\": \"C:\\\\...\\\\python.exe\" } }\n}".into();
            a.settings.onboarding_step = step.into();
            let ev = |a: &mut App, k: &str, d: serde_json::Value| {
                a.worker(Out::Event(json!({"type": k, "data": d}).to_string()), 10.0);
            };
            if name == "panel" || name == "history" {
                ev(
                    &mut a,
                    "task.updated",
                    json!({"task_id": 1, "title": "Open my downloads folder", "state": "done", "notes": []}),
                );
                a.tasks[0].started -= 5_400_000;
                a.tasks[0].ended = Some(a.tasks[0].started + 4_200);
                ev(
                    &mut a,
                    "task.updated",
                    json!({"task_id": 2, "title": "Search for Jev", "state": "active", "notes": []}),
                );
                a.active = true;
                a.tasks[0].started -= 7_000;
                for (i, l) in ["click 10 20", "type \"Jev\"", "press ctrl+s"].iter().enumerate() {
                    let id = format!("c{i}");
                    ev(
                        &mut a,
                        "computer.commands",
                        json!({"cmds": [{"cmd_id": id, "line": l}]}),
                    );
                    ev(
                        &mut a,
                        "clock.report",
                        json!({"cmd_id": id, "obs": 90.0, "net": 40.0, "inf": 500.0 + 300.0 * i as f64, "disp": 60.0, "app": 120.0, "fb": 90.0}),
                    );
                }
                ev(&mut a, "computer.label.updated", json!({"label": "Working"}));
                ev(
                    &mut a,
                    "confirm.request",
                    json!({"confirm_id": "q", "cmd_id": "c9", "summary": "Press Search", "countdown_s": 5.0}),
                );
                if step.is_empty() {
                    ev(&mut a, "say", json!({"text": "I found one result: Jev Lindqvist."}));
                    ev(
                        &mut a,
                        "task.updated",
                        json!({"task_id": 2, "title": "Search for Jev", "state": "done", "notes": []}),
                    );
                    a.worker(Out::Ended(None), 12.0);
                }
            }
            let state = a.view(12.0);
            let show = if name == "settings" {
                format!("take({{show:{{pane:'{step}'}}}});")
            } else {
                String::new()
            };
            let html = pages::page(name, "x").replace(
                "</script></body>",
                &format!("</script><script nonce=\"x\">take({state});{show}</script></body>"),
            );
            std::fs::write(
                format!("{dir}/{name}-{step}-{}.html", if dark { "dark" } else { "light" }),
                html,
            )
            .unwrap();
        }
    }
}
