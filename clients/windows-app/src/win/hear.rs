//! Speech to text on this PC with Windows' own recognizer (SAPI): nothing is
//! sent, nothing is downloaded, and it runs only for the moment it is needed.

use std::time::{Duration, Instant};

use windows::Win32::Globalization::LocaleNameToLCID;
use windows::Win32::Media::Audio::{WAVE_FORMAT_PCM, WAVEFORMATEX};
use windows::Win32::Media::Speech::{
    IEnumSpObjectTokens, ISpObjectToken, ISpObjectTokenCategory, ISpRecoResult, ISpRecognizer, ISpStream,
    SPCAT_RECOGNIZERS, SPEI_END_SR_STREAM, SPEI_RECOGNITION, SPEVENT, SPLO_STATIC, SPRS_ACTIVE, SPRST_ACTIVE_ALWAYS,
    SpInprocRecognizer, SpObjectTokenCategory, SpStream,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, Result, w};

use super::echo::Com;
use crate::voice::resample;

const RATE: u32 = 16_000;
/// SPDFID_WaveFormatEx (sapi.h).
const WAVE: windows::core::GUID = windows::core::GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);
/// The two events SAPI wants on whatever else is asked for (SPFEI).
const ALWAYS: u64 = (1 << 30) | (1 << 33);

/// A recognizer of this language ("" takes Windows' own order).
fn recognizer(language: &str) -> Result<Option<ISpObjectToken>> {
    // SAFETY: COM is initialized on this thread; out values are checked.
    unsafe {
        let all: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_INPROC_SERVER)?;
        all.SetId(SPCAT_RECOGNIZERS, false)?;
        let list: IEnumSpObjectTokens = all.EnumTokens(PCWSTR::null(), PCWSTR::null())?;
        // The low ten bits of a language number say which language it is.
        let want = LocaleNameToLCID(&HSTRING::from(language), 0) & 0x3FF;
        loop {
            let mut one: Option<ISpObjectToken> = None;
            let _ = list.Next(1, &mut one, None);
            let Some(token) = one else { return Ok(None) };
            if language.is_empty() || languages(&token).iter().any(|l| l & 0x3FF == want) {
                return Ok(Some(token));
            }
        }
    }
}

/// "409;9": the languages a recognizer knows.
fn languages(token: &ISpObjectToken) -> Vec<u32> {
    // SAFETY: the text SAPI allocated is copied, then freed once.
    unsafe {
        let Ok(p) = token
            .OpenKey(w!("Attributes"))
            .and_then(|a| a.GetStringValue(w!("Language")))
        else {
            return Vec::new();
        };
        text(p)
            .split(';')
            .filter_map(|l| u32::from_str_radix(l.trim(), 16).ok())
            .collect()
    }
}

/// SAFETY: `p` is a text SAPI allocated for the caller, or null.
unsafe fn text(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: as the caller promises.
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}

/// Whether this PC can turn this language into text by itself.
pub fn ready(language: &str) -> bool {
    let _com = Com::start();
    recognizer(language).ok().flatten().is_some()
}

/// What was said in this recording (24 kHz PCM16 mono); empty: no words.
pub fn words(pcm: &[u8], language: &str) -> std::result::Result<String, String> {
    let _com = Com::start();
    let token = recognizer(language)
        .ok()
        .flatten()
        .ok_or("Windows has no speech recognition for this language on this PC.")?;
    // Its last word needs a moment of silence after it.
    let mut sound = resample(pcm, 24_000, RATE);
    sound.resize(sound.len() + RATE as usize, 0);
    recognize(&token, &sound).map_err(|e| format!("Windows' speech recognition did not work: {}", e.message()))
}

fn recognize(token: &ISpObjectToken, sound: &[u8]) -> Result<String> {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let seconds = sound.len() as u64 / u64::from(RATE * 2);
    let deadline = Instant::now() + Duration::from_secs(10 + 2 * seconds);
    // SAFETY: COM is initialized on this thread. SAPI copies the sound, and
    // each event's result is taken over (released) exactly once.
    unsafe {
        let r: ISpRecognizer = CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_INPROC_SERVER)?;
        r.SetRecognizer(token)?;
        let stream: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_INPROC_SERVER)?;
        let memory = SHCreateMemStream(Some(sound)).ok_or(windows::Win32::Foundation::E_OUTOFMEMORY)?;
        stream.SetBaseStream(&memory, &WAVE, &format)?;
        r.SetInput(&stream, true)?;
        let context = r.CreateRecoContext()?;
        context.SetNotifyWin32Event()?;
        let wanted = ALWAYS | (1 << SPEI_RECOGNITION.0) | (1 << SPEI_END_SR_STREAM.0);
        context.SetInterest(wanted, wanted)?;
        let grammar = context.CreateGrammar(1)?;
        grammar.LoadDictation(PCWSTR::null(), SPLO_STATIC)?;
        grammar.SetDictationState(SPRS_ACTIVE)?;
        r.SetRecoState(SPRST_ACTIVE_ALWAYS)?;
        let mut said: Vec<String> = Vec::new();
        let mut over = false;
        while !over && Instant::now() < deadline {
            let _ = context.WaitForNotifyEvent(200);
            loop {
                let (mut e, mut n) = (SPEVENT::default(), 0);
                if context.GetEvents(1, &mut e, &mut n).is_err() || n == 0 {
                    break;
                }
                // The event's number is in the low half, what it carries in the high one.
                let (id, carries) = (e._bitfield & 0xFFFF, e._bitfield >> 16);
                over |= id == SPEI_END_SR_STREAM.0;
                const OBJECT: i32 = 3; // SPET_LPARAM_IS_OBJECT
                if carries != OBJECT || e.lParam.0 == 0 {
                    continue;
                }
                let object = windows::core::IUnknown::from_raw(e.lParam.0 as *mut _);
                if id == SPEI_RECOGNITION.0
                    && let Ok(result) = object.cast::<ISpRecoResult>()
                {
                    let mut p = PWSTR::null();
                    const ALL: u32 = 0xFFFF_FFFF; // SP_GETWHOLEPHRASE
                    if result.GetText(ALL, ALL, true, &mut p, None).is_ok() {
                        said.push(text(p).trim().to_string());
                    }
                }
            }
        }
        said.retain(|s| !s.is_empty());
        Ok(said.join(" "))
    }
}
