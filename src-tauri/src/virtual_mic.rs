//! Detect / install the virtual audio device that carries live-translation
//! audio into Google Meet & co. as a selectable microphone.
//!
//! The two platforms differ in kind, not just in detail:
//!
//! **macOS** — Parley ships its own device. The Developer-ID-signed
//! `ParleyMicrophone.driver` HAL bundle rides inside Parley.app as a resource
//! (built and signed by CI — see `.github/workflows/release.yml`), and
//! installing is an admin copy into `/Library/Audio/Plug-Ins/HAL` via
//! `osascript`'s `with administrator privileges` — macOS's native password /
//! Touch ID dialog, no Terminal. (A `.pkg` container was tried first, but a pkg
//! nested in the app fails notarization without a separate "Developer ID
//! Installer" identity; a signed .driver resource passes.)
//!
//! **Windows** — Parley cannot ship a device. A Windows virtual audio device
//! needs a WHQL-signed driver package installed through a channel separate from
//! the app itself, which is out of scope for an Apache-2.0 desktop bundle.
//! Instead we detect the established free third-party cable — VB-Audio's
//! VB-CABLE, or VoiceMeeter, which publishes the same kind of endpoint — and
//! treat its presence as the feature's precondition. `install_virtual_mic`
//! opens the vendor's download page rather than installing anything, and
//! `pkg_available` is false so the UI offers "Get VB-CABLE" instead of
//! "Install".
//!
//! Dev builds on macOS bundle only an empty placeholder dir (see build.rs); the
//! lookup then falls back to the locally built `virtual-mic/build/…driver`.

use serde::Serialize;
use tauri::AppHandle;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VirtualMicStatus {
    /// The device is live in the OS audio stack (visible to output
    /// enumeration) — the definitive "it works" signal.
    device_visible: bool,
    /// The driver exists on disk. On macOS this can briefly disagree with
    /// `device_visible` (a bundle copied in but coreaudiod not yet reloaded);
    /// on Windows there is no separate on-disk check, so it tracks visibility.
    driver_installed: bool,
    /// Parley can install the device itself. True on macOS when a driver bundle
    /// is available; always false on Windows, where the UI links out instead.
    pkg_available: bool,
    /// The device name to look for / auto-select in the output picker.
    device_name: String,
    /// Where to send the user when Parley can't install the device itself.
    /// `None` on macOS — nothing to link to, the button installs directly.
    download_url: Option<&'static str>,
}

#[cfg(target_os = "macos")]
mod imp {
    use std::path::PathBuf;

    use tauri::{AppHandle, Manager};

    /// Where coreaudiod loads HAL plug-ins from.
    const HAL_DIR: &str = "/Library/Audio/Plug-Ins/HAL";
    /// The driver bundle name (matches virtual-mic/CMakeLists DRIVER_NAME).
    const DRIVER_BUNDLE: &str = "ParleyMicrophone.driver";
    /// The device name the driver publishes (matches ParleyVirtualMic.cpp).
    pub const DEVICE_NAME: &str = "Parley Microphone";
    /// A usable driver bundle has its Mach-O at this relative path; the dev
    /// placeholder is an empty directory (see build.rs).
    const DRIVER_BINARY: &str = "Contents/MacOS/ParleyMicrophone";

    pub const DOWNLOAD_URL: Option<&'static str> = None;

    /// Locate a usable driver bundle: the bundled resource (release builds — CI
    /// drops the signed .driver into virtualmic/), else the locally built one
    /// (dev). `None` when neither exists.
    fn find_driver(app: &AppHandle) -> Option<PathBuf> {
        if let Ok(dir) = app.path().resource_dir() {
            let p = dir.join("virtualmic/ParleyMicrophone.driver");
            if p.join(DRIVER_BINARY).exists() {
                return Some(p);
            }
        }
        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../virtual-mic/build/ParleyMicrophone.driver");
        if dev.join(DRIVER_BINARY).exists() {
            return Some(dev);
        }
        None
    }

    /// The live device name, if the device is currently visible.
    pub fn visible_device() -> Option<String> {
        crate::audio::playback::list_output_devices()
            .into_iter()
            .find(|d| d == DEVICE_NAME)
    }

    pub fn driver_installed() -> bool {
        std::path::Path::new(HAL_DIR).join(DRIVER_BUNDLE).exists()
    }

    pub fn installable(app: &AppHandle) -> bool {
        find_driver(app).is_some()
    }

    /// Run an AppleScript that executes a privileged shell command, mapping the
    /// dismissed-dialog case (AppleScript error -128) to a stable "cancelled"
    /// error the frontend can treat as a non-failure.
    async fn run_osascript(script: String, args: &[&str]) -> Result<(), String> {
        let mut cmd = tokio::process::Command::new("/usr/bin/osascript");
        cmd.arg("-e").arg(script);
        for a in args {
            cmd.arg(a);
        }
        let out = cmd
            .output()
            .await
            .map_err(|e| format!("osascript failed to start: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("-128") {
            Err("cancelled".into())
        } else {
            Err(err.trim().to_string())
        }
    }

    pub async fn install(app: AppHandle) -> Result<(), String> {
        let driver = find_driver(&app).ok_or_else(|| {
            "no driver bundle available (dev build without \
             virtual-mic/build/ParleyMicrophone.driver)"
                .to_string()
        })?;
        // Resolve symlinks (the dev fallback path crosses the repo) before
        // handing the path to the shell.
        let driver = driver.canonicalize().map_err(|e| e.to_string())?;
        log::info!("virtual-mic: installing from {}", driver.display());

        // The source path travels through argv and AppleScript's `quoted form
        // of`, so spaces (and anything else) in the path are safe — no shell
        // injection. The destination is a compile-time constant.
        let script = format!(
            "on run argv\n\
             do shell script \"mkdir -p '{HAL_DIR}' && rm -rf '{HAL_DIR}/{DRIVER_BUNDLE}' && \
             cp -R \" & quoted form of item 1 of argv & \" '{HAL_DIR}/{DRIVER_BUNDLE}' && \
             chown -R root:wheel '{HAL_DIR}/{DRIVER_BUNDLE}' && (killall coreaudiod || true)\" \
             with prompt \"Parley needs to install the Parley Microphone audio driver.\" \
             with administrator privileges\n\
             end run"
        );
        match run_osascript(script, &[&driver.to_string_lossy()]).await {
            Ok(()) => {
                log::info!("virtual-mic: installed");
                Ok(())
            }
            Err(e) => {
                if e == "cancelled" {
                    log::info!("virtual-mic: install cancelled by user");
                } else {
                    log::error!("virtual-mic: install failed: {e}");
                }
                Err(e)
            }
        }
    }

    pub async fn uninstall() -> Result<(), String> {
        let script = format!(
            "do shell script \"rm -rf '{HAL_DIR}/{DRIVER_BUNDLE}' && \
             (killall coreaudiod || true)\" \
             with prompt \"Parley will remove the Parley Microphone audio driver.\" \
             with administrator privileges"
        );
        match run_osascript(script, &[]).await {
            Ok(()) => {
                log::info!("virtual-mic: uninstalled");
                Ok(())
            }
            Err(e) => {
                if e != "cancelled" {
                    log::error!("virtual-mic: uninstall failed: {e}");
                }
                Err(e)
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use tauri::AppHandle;

    /// The canonical device name we tell the user to look for when nothing is
    /// installed yet. VB-CABLE's *playback* endpoint is "CABLE Input" — that is
    /// what Parley plays translated audio into; the matching capture endpoint
    /// ("CABLE Output") is what the user then selects as their microphone in
    /// Meet / Zoom / Teams.
    pub const DEVICE_NAME: &str = "CABLE Input (VB-Audio Virtual Cable)";

    pub const DOWNLOAD_URL: Option<&'static str> = Some("https://vb-audio.com/Cable/");

    /// Output endpoints that feed a virtual cable. Matched case-insensitively
    /// on a substring because vendors decorate the endpoint name with the
    /// adapter — "CABLE Input (VB-Audio Virtual Cable)", "VoiceMeeter Input
    /// (VB-Audio VoiceMeeter VAIO)" and the AUX variant.
    const CABLE_MARKERS: [&str; 3] = ["cable input", "voicemeeter input", "voicemeeter aux input"];

    /// The live virtual-cable output endpoint, if one is installed.
    ///
    /// Returns the OS's actual device name rather than the canonical one, so
    /// the Settings picker and the translate output selection agree exactly
    /// with what the system reports — VoiceMeeter users have no "CABLE Input".
    pub fn visible_device() -> Option<String> {
        crate::audio::playback::list_output_devices()
            .into_iter()
            .find(|d| {
                let lower = d.to_lowercase();
                CABLE_MARKERS.iter().any(|m| lower.contains(m))
            })
    }

    pub fn driver_installed() -> bool {
        visible_device().is_some()
    }

    /// Parley never installs the cable itself on Windows (see module docs).
    pub fn installable(_app: &AppHandle) -> bool {
        false
    }

    /// Open VB-Audio's download page. The user installs the cable themselves
    /// (it carries its own installer and reboot prompt); Parley picks the
    /// endpoint up automatically on the next status poll.
    ///
    /// Returns `manual-install` — not a failure, a hand-off the frontend
    /// renders as "finish the install, then come back".
    pub async fn install(_app: AppHandle) -> Result<(), String> {
        let url = DOWNLOAD_URL.expect("windows always carries a download url");
        crate::permissions::open_external_url(url);
        log::info!("virtual-mic: opened the VB-CABLE download page");
        Err("manual-install".into())
    }

    /// Removal goes through Windows' own Apps & features — VB-CABLE registers a
    /// proper uninstaller, and deleting the endpoint from under it would leave
    /// the device half-registered.
    pub async fn uninstall() -> Result<(), String> {
        crate::permissions::open_external_url("ms-settings:appsfeatures");
        Err("manual-uninstall".into())
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    use tauri::AppHandle;

    pub const DEVICE_NAME: &str = "";
    pub const DOWNLOAD_URL: Option<&'static str> = None;

    pub fn visible_device() -> Option<String> {
        None
    }
    pub fn driver_installed() -> bool {
        false
    }
    pub fn installable(_app: &AppHandle) -> bool {
        false
    }
    pub async fn install(_app: AppHandle) -> Result<(), String> {
        Err("unsupported platform".into())
    }
    pub async fn uninstall() -> Result<(), String> {
        Err("unsupported platform".into())
    }
}

#[tauri::command]
pub fn virtual_mic_status(app: AppHandle) -> VirtualMicStatus {
    let visible = imp::visible_device();
    VirtualMicStatus {
        device_visible: visible.is_some(),
        driver_installed: imp::driver_installed(),
        pkg_available: imp::installable(&app),
        // Report the device that is actually there; fall back to the canonical
        // name so the UI can still say what to look for when nothing is found.
        device_name: visible.unwrap_or_else(|| imp::DEVICE_NAME.to_string()),
        download_url: imp::DOWNLOAD_URL,
    }
}

/// Install the virtual microphone.
///
/// macOS really installs it (native admin prompt → copy the signed `.driver`
/// into the HAL folder → reload coreaudiod → the device appears). Windows opens
/// VB-Audio's download page and returns `manual-install`, which the frontend
/// treats as a hand-off to the vendor rather than a failure.
#[tauri::command]
pub async fn install_virtual_mic(app: AppHandle) -> Result<(), String> {
    imp::install(app).await
}

/// Remove the virtual microphone (macOS), or open Apps & features so the user
/// can remove VB-CABLE themselves (Windows).
#[tauri::command]
pub async fn uninstall_virtual_mic() -> Result<(), String> {
    imp::uninstall().await
}
