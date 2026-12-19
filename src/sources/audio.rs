//! Listens to what the computer plays. Nothing is stored or sent: each moment
//! of sound becomes the height of some bars and is forgotten.
use super::{
    Outlet,
    spectrum::{Analyzer, Spectrum},
};
use std::{
    slice,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Media::Audio::{
            AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
            Endpoints::{IAudioEndpointVolume, IAudioMeterInformation},
            IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
            WAVEFORMATEX, WAVEFORMATEXTENSIBLE, eConsole, eRender,
        },
        System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            CoUninitialize,
        },
    },
    core::{GUID, Result},
};

const FRAME: Duration = Duration::from_millis(33);
/// While nothing sounds the device is released, because an open stream may keep
/// the computer awake. Only its volume meter is looked at.
const QUIET: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_millis(200);
/// Before trying again after an error, such as having no speakers.
const RETRY: Duration = Duration::from_secs(5);
/// How often to check that it is still the device in use.
const CHECK: Duration = Duration::from_secs(3);
/// Units of 100 ns that the device keeps for us.
const BUFFER: i64 = 2_000_000;

pub fn run(outlet: Outlet<Spectrum>) {
    // SAFETY: undone below by the same thread, when no object is left.
    let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    loop {
        let keep = listen(&outlet).unwrap_or(true);
        if !keep {
            break;
        }
        outlet.publish(Spectrum::default());
        if !outlet.wait(RETRY) {
            break;
        }
    }
    if started {
        // SAFETY: see above.
        unsafe { CoUninitialize() };
    }
}

/// Follows the default device until it changes (true) or the source has to end
/// (false).
fn listen(outlet: &Outlet<Spectrum>) -> Result<bool> {
    // SAFETY: plain calls to objects that are alive.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let id = name(&device)?;
        let meter: IAudioMeterInformation = device.Activate(CLSCTX_ALL, None)?;
        let control: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        let mut volume = Volume::read(&control);
        outlet.publish(volume.on(Spectrum::default()));
        loop {
            // Waiting for something to sound. Muted or at zero, the meter stays
            // at zero too, so the volume is followed here.
            while meter.GetPeakValue()? <= 0. {
                if !outlet.wait(LOOK) {
                    return Ok(false);
                }
                let now = Volume::read(&control);
                if now != volume {
                    volume = now;
                    outlet.publish(volume.on(Spectrum::default()));
                }
                if name(&devices.GetDefaultAudioEndpoint(eRender, eConsole)?)? != id {
                    return Ok(true);
                }
            }
            let stream = Stream::open(&device)?;
            let mut analyzer = Analyzer::new(stream.format.rate);
            let (mut heard, mut checked) = (Instant::now(), Instant::now());
            let mut last = Instant::now();
            while heard.elapsed() < QUIET {
                if !outlet.wait(FRAME) {
                    return Ok(false);
                }
                let sound = stream.read(&mut analyzer)?;
                let now = Instant::now();
                if sound {
                    heard = now;
                }
                volume = Volume::read(&control);
                outlet.publish(volume.on(analyzer.frame(now - last, sound)));
                last = now;
                if checked.elapsed() > CHECK {
                    checked = now;
                    if name(&devices.GetDefaultAudioEndpoint(eRender, eConsole)?)? != id {
                        return Ok(true);
                    }
                }
            }
            outlet.publish(volume.on(Spectrum::default()));
        }
    }
}

/// What Windows keeps apart from the sound itself.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Volume {
    level: Option<f32>,
    muted: bool,
}

impl Volume {
    fn read(control: &IAudioEndpointVolume) -> Self {
        // SAFETY: plain calls to an object that is alive.
        unsafe {
            Self {
                level: control.GetMasterVolumeLevelScalar().ok(),
                muted: control.GetMute().is_ok_and(|muted| muted.as_bool()),
            }
        }
    }

    fn on(self, spectrum: Spectrum) -> Spectrum {
        Spectrum {
            volume: self.level,
            muted: self.muted,
            ..spectrum
        }
    }
}

fn name(device: &IMMDevice) -> Result<String> {
    // SAFETY: the text is NUL terminated and ours to free.
    unsafe {
        let id = device.GetId()?;
        let name = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0.cast()));
        Ok(name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Format {
    rate: u32,
    channels: usize,
    /// 32 bit floats, instead of 16 bit integers.
    float: bool,
}

impl Format {
    /// The mix of Windows is made of floats. Integers are only a precaution.
    unsafe fn read(format: *const WAVEFORMATEX) -> Option<Self> {
        const EXTENSIBLE: u16 = 0xFFFE;
        const FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
        const INTEGER: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
        // SAFETY: the caller gives a valid format, and its tag and size say when
        // it is the extended one. The structures are packed, so they are copied.
        unsafe {
            let base = *format;
            let (tag, bits, extra) = (base.wFormatTag, base.wBitsPerSample, base.cbSize);
            let kind = if tag == EXTENSIBLE && extra >= 22 {
                (*format.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat
            } else {
                GUID {
                    data1: tag.into(),
                    ..INTEGER
                }
            };
            let float = match (kind, bits) {
                (FLOAT, 32) => true,
                (INTEGER, 16) => false,
                _ => return None,
            };
            Some(Self {
                rate: base.nSamplesPerSec,
                channels: base.nChannels.max(1).into(),
                float,
            })
        }
    }
}

/// Stops when it is dropped.
struct Stream {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    format: Format,
}

impl Stream {
    unsafe fn open(device: &IMMDevice) -> Result<Self> {
        // SAFETY: the format is freed once, after its last use.
        unsafe {
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let mix = client.GetMixFormat()?;
            let format = Format::read(mix);
            let ready = client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                BUFFER,
                0,
                mix,
                None,
            );
            CoTaskMemFree(Some(mix.cast()));
            ready?;
            let format = format.ok_or(windows::Win32::Foundation::E_NOTIMPL)?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Self {
                client,
                capture,
                format,
            })
        }
    }

    /// Takes everything that is waiting. Returns whether something sounds.
    unsafe fn read(&self, analyzer: &mut Analyzer) -> Result<bool> {
        let Format {
            channels, float, ..
        } = self.format;
        let mut sound = false;
        // SAFETY: each buffer is read before it is released, and it has as many
        // samples as it says, of the kind that the format says.
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let count = frames as usize * channels;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 && !data.is_null() {
                    let mut push = |mono: f32| {
                        let mono = if mono.is_finite() { mono } else { 0. };
                        // Below 16 bits it is only noise of the mixer.
                        sound |= mono.abs() > 3e-5;
                        analyzer.push(mono);
                    };
                    let part = 1. / channels as f32;
                    if float {
                        let samples = slice::from_raw_parts(data.cast::<f32>(), count);
                        for frame in samples.chunks_exact(channels) {
                            push(frame.iter().sum::<f32>() * part);
                        }
                    } else {
                        let samples = slice::from_raw_parts(data.cast::<i16>(), count);
                        for frame in samples.chunks_exact(channels) {
                            let sum: f32 = frame.iter().map(|v| f32::from(*v) / 32768.).sum();
                            push(sum * part);
                        }
                    }
                }
                self.capture.ReleaseBuffer(frames)?;
            }
        }
        Ok(sound)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: a live object. Stopping twice is not a problem.
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_are_recognised() {
        let plain = |tag, bits| WAVEFORMATEX {
            wFormatTag: tag,
            nChannels: 2,
            nSamplesPerSec: 48000,
            wBitsPerSample: bits,
            ..Default::default()
        };
        // SAFETY: valid formats that outlive each call.
        let read = |format: &WAVEFORMATEX| unsafe { Format::read(format) };
        let float = |float| {
            Some(Format {
                rate: 48000,
                channels: 2,
                float,
            })
        };
        assert_eq!(read(&plain(3, 32)), float(true));
        assert_eq!(read(&plain(1, 16)), float(false));
        assert_eq!(read(&plain(1, 24)), None);
        assert_eq!(read(&plain(85, 0)), None);
    }
}
