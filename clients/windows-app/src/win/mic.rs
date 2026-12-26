//! The microphone, open only between `Mic::start` and its drop: PCM16
//! 24 kHz mono in 40 ms pieces, converted by Windows.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::{
    CALLBACK_EVENT, HWAVEIN, WAVE_FORMAT_PCM, WAVE_MAPPED, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WAVEINCAPSW, WHDR_DONE,
    waveInAddBuffer, waveInClose, waveInGetDevCapsW, waveInGetNumDevs, waveInOpen, waveInPrepareHeader, waveInReset,
    waveInStart, waveInUnprepareHeader,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::PSTR;

use crate::voice::decibels;

const PIECE: usize = 24_000 * 2 * 40 / 1000;
const PIECES: usize = 6;

pub fn names() -> Vec<String> {
    // SAFETY: caps is a valid out structure of the stated size.
    unsafe {
        (0..waveInGetNumDevs())
            .filter_map(|i| {
                let mut caps = WAVEINCAPSW::default();
                (waveInGetDevCapsW(i as usize, &mut caps, size_of::<WAVEINCAPSW>() as u32) == 0).then(|| {
                    let name = caps.szPname;
                    String::from_utf16_lossy(&name).trim_end_matches('\0').to_string()
                })
            })
            .collect()
    }
}

pub struct Mic {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// Loudness 0..=1000 of the last piece.
    pub level: Arc<AtomicU32>,
    pub failed: Arc<AtomicBool>,
    /// The sound of the speakers is being taken out.
    pub cancelled: Arc<AtomicBool>,
}

impl Mic {
    /// `sink` gets every piece, on the recording thread.
    pub fn start(name: &str, mut sink: impl FnMut(Vec<u8>) + Send + 'static) -> Mic {
        Mic::open(name, false, move |pcm, _| sink(pcm))
    }

    /// `cancel`: without the sound of the speakers, where this PC can do
    /// that; `sink` hears with every piece whether it was.
    pub fn open(name: &str, cancel: bool, mut sink: impl FnMut(Vec<u8>, bool) + Send + 'static) -> Mic {
        let (stop, level, failed, cancelled) = (
            Arc::<AtomicBool>::default(),
            Arc::<AtomicU32>::default(),
            Arc::<AtomicBool>::default(),
            Arc::<AtomicBool>::default(),
        );
        let device = names().iter().position(|n| n == name).map(|i| i as u32);
        // An unplugged microphone: the default one, as below.
        let name = device.map(|_| name.to_string()).unwrap_or_default();
        let (s, l, f, c) = (stop.clone(), level.clone(), failed.clone(), cancelled.clone());
        let thread = std::thread::Builder::new()
            .name("airborne-mic".into())
            .spawn(move || {
                if cancel {
                    let clean = super::echo::record(&name, &s, &mut |pcm| {
                        c.store(true, Ordering::SeqCst);
                        l.store(loudness(&pcm), Ordering::Relaxed);
                        sink(pcm, true);
                    });
                    c.store(false, Ordering::SeqCst);
                    if clean.is_ok() {
                        return;
                    }
                }
                if record(device, &s, &l, &mut |pcm| sink(pcm, false)).is_none() {
                    f.store(true, Ordering::SeqCst);
                }
            })
            .ok();
        Mic {
            stop,
            thread,
            level,
            failed,
            cancelled,
        }
    }
}

impl Drop for Mic {
    /// Returns once the last piece was handed over and the device is closed.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn record(device: Option<u32>, stop: &AtomicBool, level: &AtomicU32, sink: &mut dyn FnMut(Vec<u8>)) -> Option<()> {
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
    // SAFETY: buffers and headers stay in place (their vectors are never
    // resized) until waveInReset gave them all back and the device is closed.
    unsafe {
        let event = CreateEventW(None, false, false, None).ok()?;
        let mut h = HWAVEIN::default();
        let mut open = |id: u32, mapped: bool| {
            let flags = if mapped {
                CALLBACK_EVENT | WAVE_MAPPED
            } else {
                CALLBACK_EVENT
            };
            waveInOpen(Some(&mut h), id, &format, Some(event.0 as usize), None, flags) == 0
        };
        // The chosen device; unplugged or refused, the system default.
        if !(device.is_some_and(|d| open(d, true)) || open(WAVE_MAPPER, false)) {
            let _ = CloseHandle(event);
            return None;
        }
        let mut data = vec![vec![0u8; PIECE]; PIECES];
        let mut heads: Vec<WAVEHDR> = data
            .iter_mut()
            .map(|d| WAVEHDR {
                lpData: PSTR(d.as_mut_ptr()),
                dwBufferLength: PIECE as u32,
                ..Default::default()
            })
            .collect();
        for head in &mut heads {
            waveInPrepareHeader(h, head, size);
            waveInAddBuffer(h, head, size);
        }
        let ok = waveInStart(h) == 0;
        let mut next = 0;
        loop {
            let last = !ok || stop.load(Ordering::SeqCst);
            if last {
                waveInReset(h); // gives back what was recorded so far
            } else {
                WaitForSingleObject(event, 60);
            }
            for _ in 0..PIECES {
                let head = &mut heads[next];
                if std::ptr::read_volatile(&raw const head.dwFlags) & WHDR_DONE == 0 {
                    break;
                }
                let piece = data[next][..head.dwBytesRecorded as usize].to_vec();
                next = (next + 1) % PIECES;
                if !piece.is_empty() {
                    level.store(loudness(&piece), Ordering::Relaxed);
                    sink(piece);
                }
                if !last {
                    waveInAddBuffer(h, head, size);
                } else {
                    head.dwFlags &= !WHDR_DONE;
                }
            }
            if last {
                break;
            }
        }
        waveInReset(h);
        for head in &mut heads {
            waveInUnprepareHeader(h, head, size);
        }
        waveInClose(h);
        let _ = CloseHandle(event);
        ok.then_some(())
    }
}

fn loudness(pcm: &[u8]) -> u32 {
    (((decibels(pcm) + 55.0) / 40.0).clamp(0.0, 1.0) * 1000.0) as u32
}
