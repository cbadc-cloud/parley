pub mod microphone;
pub mod mixer;
pub mod playback;
pub mod prosody;
pub mod resample;
#[cfg(target_os = "macos")]
pub mod system_macos;
#[cfg(target_os = "windows")]
pub mod system_windows;

/// The platform's system-audio ("them") capture backend, re-exported under one
/// name so callers don't need `cfg` at every use site. macOS uses a Core Audio
/// process tap, Windows a WASAPI loopback client; both implement
/// [`AudioSource`] and both report reachability through `probe_access`.
#[cfg(target_os = "macos")]
pub use system_macos as system;
#[cfg(target_os = "windows")]
pub use system_windows as system;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::thread::JoinHandle;
use tokio::sync::mpsc::UnboundedSender;

/// Target sample rate for everything we hand to Soniox (mono, s16le).
pub const TARGET_SAMPLE_RATE: u32 = 16_000;

/// A capture backend that produces 16 kHz mono `i16` PCM on `tx` until `running`
/// is cleared. Implemented by [`microphone::Microphone`] (the "me" side) and by
/// the platform system-audio sources (the "them" side): the macOS Core Audio
/// process tap and the Windows WASAPI loopback client. A ScreenCaptureKit
/// source for older macOS can slot in behind the same trait.
pub trait AudioSource {
    /// Start capturing on a dedicated thread, returning its join handle. The
    /// thread runs until `running` becomes `false`, then releases the device.
    fn start(
        &self,
        tx: UnboundedSender<Vec<i16>>,
        running: Arc<AtomicBool>,
    ) -> anyhow::Result<JoinHandle<()>>;
}
