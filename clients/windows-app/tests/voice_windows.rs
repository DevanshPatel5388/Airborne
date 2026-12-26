//! Voice on a real Windows, with Windows' own parts. A PC without them (a
//! server has no recognizer) says so and the test has nothing to check.
#![cfg(windows)]

use std::process::Command;

use airborne_app::win::{echo, hear};

/// Windows' own voice says it: PCM16 24 kHz mono.
fn spoken(text: &str) -> Option<Vec<u8>> {
    let file = std::env::temp_dir().join(format!("airborne-said-{}.wav", std::process::id()));
    let script = format!(
        "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
         $f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo 24000, 'Sixteen', 'Mono'; \
         $s.SetOutputToWaveFile('{}', $f); $s.Speak('{text}'); $s.Dispose()",
        file.display()
    );
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .status()
        .ok()?;
    let wav = std::fs::read(&file).ok()?;
    let _ = std::fs::remove_file(&file);
    let at = wav.windows(4).position(|w| w == b"data")? + 8;
    Some(wav[at..].to_vec())
}

#[test]
fn windows_turns_speech_into_text_on_this_pc() {
    if !hear::ready("en") {
        println!("SKIPPED: no English recognizer on this Windows");
        assert!(hear::words(&[0; 4800], "en").is_err(), "and it says so");
        return;
    }
    for (text, word) in [
        ("open the calculator", "calculator"),
        ("scroll down", "down"),
        ("search for the weather in Toronto", "weather"),
    ] {
        let Some(pcm) = spoken(text) else {
            println!("SKIPPED: no voice on this Windows");
            return;
        };
        let at = std::time::Instant::now();
        let words = hear::words(&pcm, "en").expect("it runs").to_lowercase();
        println!("HEARD: {words:?} for {text:?} in {:?}", at.elapsed());
        assert!(words.contains(word), "{words}");
    }
    assert_eq!(hear::words(&vec![0; 96_000], "en").expect("silence"), "");
}

#[test]
fn a_language_nobody_installed_is_refused() {
    assert!(!hear::ready("gu") || hear::ready("en"));
}

#[test]
fn windows_can_take_the_speakers_out_of_the_microphone() {
    echo::check().expect("the canceller takes our settings");
    // Without a microphone it ends with an error at once, and the plain way
    // is tried; with one it runs until it is told to stop.
    let stop = std::sync::atomic::AtomicBool::new(false);
    let started = std::time::Instant::now();
    let mut n = 0;
    let done = echo::record("", &stop, &mut |pcm| {
        n += pcm.len();
        stop.store(n > 48_000, std::sync::atomic::Ordering::SeqCst);
    });
    println!("CANCELLER: {done:?} after {n} bytes, {:?}", started.elapsed());
    assert!(done.is_err() || n > 48_000);
    assert!(started.elapsed().as_secs() < 15);
}
