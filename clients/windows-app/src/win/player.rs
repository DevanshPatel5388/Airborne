//! Plays the live model's voice (PCM16 24 kHz mono) as it streams in. The
//! device is open only while something plays.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use windows::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveOutClose, waveOutOpen,
    waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite,
};
use windows::core::PSTR;

pub struct Player {
    /// None: drop what is left (the user spoke, or Live ended).
    tx: Sender<Option<Vec<u8>>>,
    /// Something can be heard now. The microphone sends silence meanwhile,
    /// or the model would answer its own voice from the speakers.
    pub speaking: Arc<AtomicBool>,
}

impl Player {
    pub fn new() -> Player {
        let (tx, rx) = channel();
        let speaking = Arc::<AtomicBool>::default();
        let s = speaking.clone();
        // It ends when the player is dropped.
        let _ = std::thread::Builder::new()
            .name("airborne-voice".into())
            .spawn(move || while play(&rx, &s) {});
        Player { tx, speaking }
    }
    pub fn say(&self, pcm: Vec<u8>) {
        let _ = self.tx.send(Some(pcm));
    }
    pub fn mute(&self) {
        let _ = self.tx.send(None);
    }
}

/// One stretch of speech, from its first piece until it has been heard.
/// False: the player is gone.
fn play(rx: &Receiver<Option<Vec<u8>>>, speaking: &AtomicBool) -> bool {
    let first = loop {
        match rx.recv() {
            Ok(Some(p)) if p.len() >= 2 => break p,
            Ok(_) => {}
            Err(_) => return false,
        }
    };
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: 24_000,
        nAvgBytesPerSec: 48_000,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let size = size_of::<WAVEHDR>() as u32;
    let mut alive = true;
    // SAFETY: every buffer and header is boxed, so it stays in place until
    // Windows marked it done (or waveOutReset gave it back) and it was
    // unprepared; the device is closed after the last one.
    unsafe {
        let mut h = HWAVEOUT::default();
        if waveOutOpen(Some(&mut h), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) != 0 {
            return true; // no speaker: the words are on screen
        }
        speaking.store(true, Ordering::SeqCst);
        let mut playing: Vec<(Box<WAVEHDR>, Vec<u8>)> = Vec::new();
        let mut next = Some(first);
        let mut quiet = 0;
        loop {
            if let Some(mut pcm) = next.take() {
                pcm.truncate(pcm.len() & !1);
                let mut head = Box::new(WAVEHDR {
                    lpData: PSTR(pcm.as_mut_ptr()),
                    dwBufferLength: pcm.len() as u32,
                    ..Default::default()
                });
                if waveOutPrepareHeader(h, &mut *head, size) == 0 {
                    waveOutWrite(h, &mut *head, size);
                    playing.push((head, pcm));
                }
            }
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(Some(p)) if p.len() >= 2 => next = Some(p),
                Ok(Some(_)) => {}
                Ok(None) => {
                    waveOutReset(h);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    waveOutReset(h);
                    alive = false;
                }
            }
            playing.retain_mut(|(head, _)| {
                let done = std::ptr::read_volatile(&raw const head.dwFlags) & WHDR_DONE != 0;
                if done {
                    waveOutUnprepareHeader(h, &mut **head, size);
                }
                !done
            });
            // A short gap between pieces is not the end.
            quiet = if playing.is_empty() && next.is_none() {
                quiet + 1
            } else {
                0
            };
            if quiet > 15 || !alive && playing.is_empty() {
                break;
            }
        }
        waveOutClose(h);
    }
    speaking.store(false, Ordering::SeqCst);
    alive
}
