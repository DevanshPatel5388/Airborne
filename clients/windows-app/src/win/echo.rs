//! The microphone with the sound of the speakers taken out, so Live can
//! listen while it talks: Windows' own voice capture (CWMAudioAEC). It opens
//! the microphone and listens to the speakers by itself.

use std::cell::{Cell, UnsafeCell};
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{E_POINTER, PROPERTYKEY};
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, eCapture,
};
use windows::Win32::Media::DxMediaObjects::{
    DMO_MEDIA_TYPE, DMO_OUTPUT_DATA_BUFFER, DMO_OUTPUT_DATA_BUFFERF_INCOMPLETE, IMediaBuffer, IMediaBuffer_Impl,
    IMediaObject, MoFreeMediaType, MoInitMediaType,
};
use windows::Win32::Media::MediaFoundation::{
    CWMAudioAEC, FORMAT_WaveFormatEx, MEDIASUBTYPE_PCM, MEDIATYPE_Audio, SINGLE_CHANNEL_AEC,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, STGM_READ,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::core::{Interface, Result, implement};

use crate::voice::resample;

const RATE: u32 = 16_000;
/// 200 ms of sound; more than a turn of the loop leaves behind.
const ROOM: usize = RATE as usize * 2 / 5;
/// A canceller that hands over nothing for this long does not work here.
const DEAD: Duration = Duration::from_secs(3);

/// MFPKEY_WMAAECMA_* (wmcodecdsp.h).
const fn key(pid: u32) -> PROPERTYKEY {
    PROPERTYKEY {
        fmtid: windows::core::GUID::from_u128(0x6f52c567_0360_4bd2_9617_ccbf1421c939),
        pid,
    }
}
const SYSTEM_MODE: PROPERTYKEY = key(2);
const DEVICES: PROPERTYKEY = key(4);

#[implement(IMediaBuffer)]
struct Buffer {
    data: Box<UnsafeCell<[u8; ROOM]>>,
    len: Cell<u32>,
}

impl IMediaBuffer_Impl for Buffer_Impl {
    fn SetLength(&self, n: u32) -> Result<()> {
        self.len.set(n.min(ROOM as u32));
        Ok(())
    }
    fn GetMaxLength(&self) -> Result<u32> {
        Ok(ROOM as u32)
    }
    fn GetBufferAndLength(&self, data: *mut *mut u8, len: *mut u32) -> Result<()> {
        if data.is_null() && len.is_null() {
            return Err(E_POINTER.into());
        }
        // SAFETY: each out pointer is checked; the block lives as long as the
        // buffer.
        unsafe {
            if !data.is_null() {
                *data = self.data.get().cast();
            }
            if !len.is_null() {
                *len = self.len.get();
            }
        }
        Ok(())
    }
}

/// The place of this microphone among Windows' own list; -1: the default.
fn position(name: &str) -> i32 {
    let find = || -> Result<Option<u32>> {
        // SAFETY: COM is initialized on this thread.
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
            let list = all.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            for i in 0..list.GetCount()? {
                let props = list.Item(i)?.OpenPropertyStore(STGM_READ)?;
                // The settings hold the first 31 letters of the name.
                if props.GetValue(&PKEY_Device_FriendlyName)?.to_string().starts_with(name) {
                    return Ok(Some(i));
                }
            }
            Ok(None)
        }
    };
    if name.is_empty() {
        return -1;
    }
    find().ok().flatten().map_or(-1, |i| i as i32)
}

/// Windows' canceller, set up for this microphone and the default speakers.
fn canceller(name: &str) -> Result<IMediaObject> {
    // SAFETY: COM is initialized on this thread; the media type is filled
    // before it is used and freed after the call copied it.
    unsafe {
        let dmo: IMediaObject = CoCreateInstance(&CWMAudioAEC, None, CLSCTX_INPROC_SERVER)?;
        let props: IPropertyStore = dmo.cast()?;
        props.SetValue(&SYSTEM_MODE, &PROPVARIANT::from(SINGLE_CHANNEL_AEC.0))?;
        // The speakers in the high half, the microphone in the low one.
        let devices = -65_536 | (position(name) & 0xFFFF);
        props.SetValue(&DEVICES, &PROPVARIANT::from(devices))?;
        let mut kind = DMO_MEDIA_TYPE::default();
        MoInitMediaType(&mut kind, size_of::<WAVEFORMATEX>() as u32)?;
        kind.majortype = MEDIATYPE_Audio;
        kind.subtype = MEDIASUBTYPE_PCM;
        kind.bFixedSizeSamples = true.into();
        kind.formattype = FORMAT_WaveFormatEx;
        kind.pbFormat.cast::<WAVEFORMATEX>().write_unaligned(WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        });
        let set = dmo.SetOutputType(0, Some(&kind), 0);
        let _ = MoFreeMediaType(&mut kind);
        set?;
        Ok(dmo)
    }
}

/// COM for the current thread, until dropped.
pub(super) struct Com(bool);

impl Com {
    pub(super) fn start() -> Com {
        // SAFETY: undone once, on the same thread, by the drop. It fails, and
        // is not undone, where the thread has COM in its other form already.
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: as above; every COM object of this thread is gone.
            unsafe { CoUninitialize() };
        }
    }
}

/// Whether this Windows has the canceller and takes our format.
pub fn check() -> Result<()> {
    let _com = Com::start();
    canceller("").map(|_| ())
}

/// Records until `stop`, 24 kHz PCM16 to `sink`. Err: it does not work with
/// this PC's devices, and the plain microphone has to do.
pub fn record(name: &str, stop: &AtomicBool, sink: &mut dyn FnMut(Vec<u8>)) -> Result<()> {
    let _com = Com::start();
    let dmo = canceller(name)?;
    let buffer = windows::core::ComObject::new(Buffer {
        data: Box::new(UnsafeCell::new([0; ROOM])),
        len: Cell::new(0),
    });
    let media: IMediaBuffer = buffer.to_interface();
    let mut heard = Instant::now();
    // SAFETY: the buffer and the out structures outlive each call; the
    // sound is copied out before the next one writes.
    unsafe {
        dmo.AllocateStreamingResources()?;
        let mut run = || -> Result<()> {
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(20));
                loop {
                    buffer.len.set(0);
                    let mut out = [DMO_OUTPUT_DATA_BUFFER {
                        pBuffer: ManuallyDrop::new(Some(media.clone())),
                        ..Default::default()
                    }];
                    let mut status = 0;
                    let done = dmo.ProcessOutput(0, &mut out, &mut status);
                    ManuallyDrop::drop(&mut out[0].pBuffer);
                    done?;
                    let n = buffer.len.get() as usize & !1;
                    if n > 0 {
                        heard = Instant::now();
                        let data = std::slice::from_raw_parts(buffer.data.get().cast::<u8>(), n);
                        sink(resample(data, RATE, 24_000));
                    }
                    if n == 0 || out[0].dwStatus & DMO_OUTPUT_DATA_BUFFERF_INCOMPLETE.0 as u32 == 0 {
                        break;
                    }
                }
                if heard.elapsed() > DEAD {
                    return Err(windows::Win32::Foundation::E_FAIL.into());
                }
            }
            Ok(())
        };
        let done = run();
        let _ = dmo.FreeStreamingResources();
        done
    }
}
