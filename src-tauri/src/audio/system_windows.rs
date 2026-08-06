//! System-audio capture on Windows via WASAPI **loopback** — the counterpart to
//! the macOS Core Audio process tap in [`super::system_macos`]. We open the
//! default render (output) endpoint in shared mode with
//! `AUDCLNT_STREAMFLAGS_LOOPBACK`, which hands us exactly what the user hears,
//! and pull it through a polling capture loop.
//!
//! This is the "them" source (the remote participants' audio). Like the macOS
//! source it sits behind the [`AudioSource`] trait, so the rest of the app does
//! not know which platform produced the PCM.
//!
//! Two things differ from macOS and are worth knowing:
//!
//! * **No permission gate.** Loopback capture of your own machine's output is
//!   not a privacy-protected operation on Windows — there is no TCC equivalent,
//!   nothing to prompt for, and [`probe_access`] only reports whether an output
//!   endpoint exists at all. (The *microphone* still has a privacy toggle; that
//!   lives in `permissions.rs`.)
//! * **Idle endpoints stop ticking.** A shared-mode loopback client delivers no
//!   packets while nothing renders audio. That would look exactly like a silent
//!   remote party, so — mirroring the macOS "kick" — we hold a silent render
//!   stream open on the same endpoint for the life of the capture, which keeps
//!   the clock running and makes the loopback deliver continuous silence
//!   instead of nothing.
//!
//!   This is not a precaution; it was measured. Capturing an idle machine for
//!   8 s on Windows 10 (Realtek endpoint, 48 kHz stereo f32):
//!
//!   | silence keeper | packets | frames  |
//!   |----------------|---------|---------|
//!   | on             | 790     | 379,200 |
//!   | off            | 0       | 0       |
//!
//!   With the keeper the loopback delivers continuous digital silence at the
//!   correct rate; without it the capture thread sees nothing whatsoever and
//!   the "them" STT session would never receive a byte.
//!
//! If setup fails this source logs, emits a warning to the frontend, and exits
//! cleanly — the meeting continues mic-only, same as macOS.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc::UnboundedSender;

use windows::core::GUID;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};

use super::resample::LinearResampler;
use super::{AudioSource, TARGET_SAMPLE_RATE};

/// `wFormatTag` values we recognise on the mix format.
const WAVE_FORMAT_PCM: u16 = 1;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

// KSDATAFORMAT_SUBTYPE_* GUIDs, spelled out rather than imported: which module
// re-exports them has moved between `windows` releases, and these values are
// frozen in the Windows SDK.
const SUBTYPE_IEEE_FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
const SUBTYPE_PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);

/// Requested capture buffer, in 100-ns units (200 ms). Shared mode treats this
/// as a hint; the engine period is what actually governs packet cadence.
const BUFFER_DURATION_HNS: i64 = 2_000_000;

/// Sample encodings we can convert to `f32`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SampleKind {
    F32,
    I16,
    I32,
}

/// Mirrors [`super::system_macos::TapAccess`] so `permissions.rs` can stay
/// platform-agnostic. Windows never reports `Denied` for loopback — there is no
/// permission to deny — so this collapses to "is there an output device".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TapAccess {
    Granted,
    Denied,
    /// No render endpoint at all (headless VM, no audio hardware).
    Unsupported,
}

/// Check that we can open the default render endpoint for loopback. Unlike the
/// macOS probe this never prompts and has no side effects, so it is safe to
/// poll — but it is kept behind the same command for symmetry.
pub fn probe_access() -> TapAccess {
    unsafe {
        let _com = ComGuard::new();
        match open_loopback_client() {
            Ok((client, format)) => {
                // Dropping the client releases it; we only wanted to know the
                // endpoint exists and accepts a loopback initialize.
                drop(client);
                free_format(format);
                TapAccess::Granted
            }
            Err(e) => {
                log::warn!("[system] loopback probe failed: {e}");
                TapAccess::Unsupported
            }
        }
    }
}

/// System-audio capture ("them"). Holds an [`AppHandle`] so the capture thread
/// can surface "loopback started but no audio is arriving" to the frontend.
pub struct SystemAudio {
    pub app: AppHandle,
}

impl AudioSource for SystemAudio {
    fn start(
        &self,
        tx: UnboundedSender<Vec<i16>>,
        running: Arc<AtomicBool>,
    ) -> Result<JoinHandle<()>> {
        let app = self.app.clone();
        let handle = std::thread::spawn(move || {
            if let Err(e) = run(tx, running, &app) {
                log::warn!("[system] loopback capture unavailable, continuing mic-only: {e}");
                let _ = app.emit(
                    "meeting://warning",
                    serde_json::json!({
                        "code": "system-audio-unavailable",
                        "message": e.to_string(),
                    }),
                );
            }
        });
        Ok(handle)
    }
}

/// Scoped `CoInitializeEx` / `CoUninitialize` for the capture thread.
///
/// A non-success HRESULT here is not fatal: `RPC_E_CHANGED_MODE` means another
/// component already initialised this thread with a different apartment, and
/// `S_FALSE` means it was already initialised with the same one. In both cases
/// COM is usable, so we record whether *we* were the ones who initialised it and
/// only uninitialise in that case.
struct ComGuard {
    owned: bool,
}

impl ComGuard {
    unsafe fn new() -> Self {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        Self { owned: hr.is_ok() }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.owned {
            unsafe { CoUninitialize() };
        }
    }
}

/// Open the default render endpoint as a loopback capture client.
///
/// Returns the initialised client alongside the mix format pointer, which the
/// caller owns and must release with [`free_format`].
unsafe fn open_loopback_client() -> Result<(IAudioClient, *mut WAVEFORMATEX)> {
    let enumerator: IMMDeviceEnumerator =
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| anyhow!("MMDeviceEnumerator unavailable: {e}"))?;

    // eRender + loopback: capture what is being played, not what a mic hears.
    let device = enumerator
        .GetDefaultAudioEndpoint(eRender, eConsole)
        .map_err(|e| anyhow!("no default output device: {e}"))?;

    let client: IAudioClient = device
        .Activate(CLSCTX_ALL, None)
        .map_err(|e| anyhow!("IAudioClient activation failed: {e}"))?;

    let format = client
        .GetMixFormat()
        .map_err(|e| anyhow!("GetMixFormat failed: {e}"))?;
    if format.is_null() {
        return Err(anyhow!("GetMixFormat returned null"));
    }

    // Shared mode is mandatory for loopback — exclusive mode has no loopback.
    if let Err(e) = client.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK,
        BUFFER_DURATION_HNS,
        0,
        format,
        None,
    ) {
        free_format(format);
        return Err(anyhow!("IAudioClient::Initialize (loopback) failed: {e}"));
    }

    Ok((client, format))
}

unsafe fn free_format(format: *mut WAVEFORMATEX) {
    if !format.is_null() {
        CoTaskMemFree(Some(format as *const _));
    }
}

/// Decode the mix format into (sample kind, channels, sample rate).
///
/// The shared-mode mix format is virtually always 32-bit float, but a few
/// drivers report `WAVE_FORMAT_EXTENSIBLE` wrapping integer PCM, so both paths
/// are handled rather than assumed.
unsafe fn describe_format(format: *const WAVEFORMATEX) -> Result<(SampleKind, usize, u32)> {
    let wfx = &*format;
    let channels = wfx.nChannels.max(1) as usize;
    let rate = wfx.nSamplesPerSec;
    let bits = wfx.wBitsPerSample;

    let kind = match wfx.wFormatTag {
        WAVE_FORMAT_IEEE_FLOAT => SampleKind::F32,
        WAVE_FORMAT_PCM => match bits {
            16 => SampleKind::I16,
            32 => SampleKind::I32,
            other => return Err(anyhow!("unsupported PCM bit depth: {other}")),
        },
        WAVE_FORMAT_EXTENSIBLE => {
            if (wfx.cbSize as usize) < 22 {
                return Err(anyhow!("WAVE_FORMAT_EXTENSIBLE with truncated cbSize"));
            }
            let ext = &*(format as *const WAVEFORMATEXTENSIBLE);
            let sub = ext.SubFormat;
            if sub == SUBTYPE_IEEE_FLOAT {
                SampleKind::F32
            } else if sub == SUBTYPE_PCM {
                match bits {
                    16 => SampleKind::I16,
                    32 => SampleKind::I32,
                    other => return Err(anyhow!("unsupported extensible PCM bit depth: {other}")),
                }
            } else {
                return Err(anyhow!("unsupported mix format subtype: {sub:?}"));
            }
        }
        other => return Err(anyhow!("unsupported wFormatTag: {other}")),
    };

    Ok((kind, channels, rate))
}

fn run(tx: UnboundedSender<Vec<i16>>, running: Arc<AtomicBool>, app: &AppHandle) -> Result<()> {
    unsafe {
        let _com = ComGuard::new();

        let (client, format) = open_loopback_client()?;
        let (kind, channels, in_rate) = match describe_format(format) {
            Ok(v) => v,
            Err(e) => {
                free_format(format);
                return Err(e);
            }
        };
        // The format was only needed to configure decoding; the client keeps
        // its own copy, so release ours now.
        free_format(format);

        log::info!(
            "[system] WASAPI loopback @ {in_rate} Hz, {channels} ch ({kind:?}) \
             → {TARGET_SAMPLE_RATE} Hz mono"
        );

        let capture: IAudioCaptureClient = client
            .GetService()
            .map_err(|e| anyhow!("IAudioCaptureClient unavailable: {e}"))?;

        client
            .Start()
            .map_err(|e| anyhow!("IAudioClient::Start failed: {e}"))?;

        // Keep the endpoint's clock running for as long as we capture (see the
        // module docs) — without this an idle machine yields zero packets and
        // the far side sounds permanently silent.
        let keeper = spawn_silence_keeper(running.clone());

        // Plain counter, not an atomic: unlike the macOS tap (whose IOProc runs
        // on a Core Audio thread) everything here happens on this one thread.
        let mut frames: u64 = 0;

        let mut resampler = LinearResampler::new(in_rate, TARGET_SAMPLE_RATE);
        let mut mono: Vec<f32> = Vec::new();
        let mut out: Vec<i16> = Vec::new();
        let started_at = Instant::now();
        let mut checked = false;

        while running.load(Ordering::Relaxed) {
            // Drain every packet currently queued, then idle briefly. Polling
            // (rather than event-driven) is the documented pattern for
            // loopback clients and avoids the event-handle quirks loopback has
            // historically had in shared mode.
            loop {
                let packet = match capture.GetNextPacketSize() {
                    Ok(p) => p,
                    Err(e) => {
                        log::warn!("[system] GetNextPacketSize failed: {e}");
                        break;
                    }
                };
                if packet == 0 {
                    break;
                }

                let mut data: *mut u8 = std::ptr::null_mut();
                let mut num_frames: u32 = 0;
                let mut flags: u32 = 0;
                if let Err(e) =
                    capture.GetBuffer(&mut data, &mut num_frames, &mut flags, None, None)
                {
                    log::warn!("[system] GetBuffer failed: {e}");
                    break;
                }

                let n = num_frames as usize;
                if n > 0 {
                    frames += n as u64;
                    mono.clear();
                    mono.reserve(n);
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        // The engine signals digital silence by flagging the
                        // packet rather than zeroing it — the buffer contents
                        // are undefined, so synthesise the silence ourselves.
                        mono.resize(n, 0.0);
                    } else {
                        downmix(data, n, channels, kind, &mut mono);
                    }
                    out.clear();
                    resampler.process(&mono, &mut out);
                    if !out.is_empty() && tx.send(std::mem::take(&mut out)).is_err() {
                        // Receiver gone — the meeting stopped.
                        let _ = capture.ReleaseBuffer(num_frames);
                        running.store(false, Ordering::Relaxed);
                        break;
                    }
                }

                if let Err(e) = capture.ReleaseBuffer(num_frames) {
                    log::warn!("[system] ReleaseBuffer failed: {e}");
                    break;
                }
            }

            if !checked && started_at.elapsed() >= Duration::from_secs(3) {
                checked = true;
                if frames == 0 {
                    log::warn!("[system] loopback delivered no frames in 3s");
                    let _ = app.emit(
                        "meeting://warning",
                        serde_json::json!({ "code": "system-audio-silent" }),
                    );
                } else {
                    crate::permissions::note_system_audio_granted();
                }
            }

            std::thread::sleep(Duration::from_millis(10));
        }

        let _ = client.Stop();
        // The keeper watches the same `running` flag, so this is a short wait.
        let _ = keeper.join();
    }
    Ok(())
}

/// Downmix one interleaved WASAPI packet to mono `f32`.
///
/// # Safety
/// `data` must point to at least `frames * channels` samples of `kind`.
unsafe fn downmix(
    data: *const u8,
    frames: usize,
    channels: usize,
    kind: SampleKind,
    out: &mut Vec<f32>,
) {
    let total = frames * channels;
    match kind {
        SampleKind::F32 => {
            let s = std::slice::from_raw_parts(data as *const f32, total);
            for f in 0..frames {
                let mut acc = 0.0f32;
                for c in 0..channels {
                    acc += s[f * channels + c];
                }
                out.push(acc / channels as f32);
            }
        }
        SampleKind::I16 => {
            let s = std::slice::from_raw_parts(data as *const i16, total);
            for f in 0..frames {
                let mut acc = 0.0f32;
                for c in 0..channels {
                    acc += s[f * channels + c] as f32 / 32768.0;
                }
                out.push(acc / channels as f32);
            }
        }
        SampleKind::I32 => {
            let s = std::slice::from_raw_parts(data as *const i32, total);
            for f in 0..frames {
                let mut acc = 0.0f32;
                for c in 0..channels {
                    acc += s[f * channels + c] as f32 / 2_147_483_648.0;
                }
                out.push(acc / channels as f32);
            }
        }
    }
}

/// Hold a silent render stream open on the default output device so the
/// loopback client keeps receiving packets while the machine is otherwise idle.
///
/// Returns a handle that stops the stream when dropped (via `running`, which the
/// caller clears on teardown). Failures are logged and ignored — the capture
/// still works whenever something is actually playing, which is the common case
/// during a real meeting.
fn spawn_silence_keeper(running: Arc<AtomicBool>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

        let Some(dev) = cpal::default_host().default_output_device() else {
            log::warn!("[system] silence keeper: no default output device");
            return;
        };
        let Ok(cfg) = dev.default_output_config() else {
            log::warn!("[system] silence keeper: no default output config");
            return;
        };
        let sample_format = cfg.sample_format();
        let cfg: cpal::StreamConfig = cfg.into();

        // Build a stream that writes zeros forever. `cpal::Stream` is !Send, so
        // it must be created and dropped on this thread.
        let stream = match sample_format {
            cpal::SampleFormat::F32 => dev.build_output_stream(
                &cfg,
                |data: &mut [f32], _: &cpal::OutputCallbackInfo| data.fill(0.0),
                |e| log::warn!("[system] silence keeper stream error: {e}"),
                None,
            ),
            cpal::SampleFormat::I16 => dev.build_output_stream(
                &cfg,
                |data: &mut [i16], _: &cpal::OutputCallbackInfo| data.fill(0),
                |e| log::warn!("[system] silence keeper stream error: {e}"),
                None,
            ),
            cpal::SampleFormat::U16 => dev.build_output_stream(
                &cfg,
                |data: &mut [u16], _: &cpal::OutputCallbackInfo| data.fill(u16::MAX / 2),
                |e| log::warn!("[system] silence keeper stream error: {e}"),
                None,
            ),
            other => {
                log::warn!("[system] silence keeper: unsupported output format {other:?}");
                return;
            }
        };

        let stream = match stream {
            Ok(s) => s,
            Err(e) => {
                log::warn!("[system] silence keeper: output stream failed: {e}");
                return;
            }
        };
        if let Err(e) = stream.play() {
            log::warn!("[system] silence keeper: play failed: {e}");
            return;
        }
        while running.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
        }
        drop(stream);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The subtype GUIDs are load-bearing (they decide how we reinterpret the
    /// raw packet bytes), so pin their values against the Windows SDK.
    #[test]
    fn subtype_guids_match_the_sdk() {
        assert_eq!(
            format!("{:?}", SUBTYPE_IEEE_FLOAT).to_uppercase(),
            "00000003-0000-0010-8000-00AA00389B71"
        );
        assert_eq!(
            format!("{:?}", SUBTYPE_PCM).to_uppercase(),
            "00000001-0000-0010-8000-00AA00389B71"
        );
    }

    /// A 2-channel f32 packet must average down to mono, sample-for-sample.
    #[test]
    fn downmix_averages_stereo_f32() {
        let interleaved: [f32; 6] = [1.0, 0.0, 0.5, 0.5, -1.0, 1.0];
        let mut out = Vec::new();
        unsafe {
            downmix(
                interleaved.as_ptr() as *const u8,
                3,
                2,
                SampleKind::F32,
                &mut out,
            );
        }
        assert_eq!(out, vec![0.5, 0.5, 0.0]);
    }

    /// i16 packets scale into the same [-1, 1] range the resampler expects.
    #[test]
    fn downmix_scales_i16_to_unit_range() {
        let interleaved: [i16; 4] = [32767, 32767, -32768, -32768];
        let mut out = Vec::new();
        unsafe {
            downmix(
                interleaved.as_ptr() as *const u8,
                2,
                2,
                SampleKind::I16,
                &mut out,
            );
        }
        assert!((out[0] - 0.999_97).abs() < 1e-4, "got {}", out[0]);
        assert!((out[1] + 1.0).abs() < 1e-6, "got {}", out[1]);
    }
}
