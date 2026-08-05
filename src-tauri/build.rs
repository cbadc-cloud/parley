fn main() {
    // The virtual-mic driver (virtualmic/ParleyMicrophone.driver) is a bundled
    // resource produced by CI (see .github/workflows/release.yml), not committed.
    // tauri-build hard-fails on a missing resource path, so materialize an empty
    // placeholder for dev/local builds — the runtime treats a tiny file as "not
    // bundled" and falls back to the locally built pkg (see virtual_mic.rs).
    //
    // macOS only: it is the only platform whose bundle.resources lists the
    // driver. Windows ships no driver at all (see virtual_mic.rs) and its
    // resource list lives in tauri.windows.conf.json, so creating the
    // placeholder there would leave a stray empty directory in the tree.
    #[cfg(target_os = "macos")]
    {
        let driver = std::path::Path::new("virtualmic/ParleyMicrophone.driver");
        if !driver.exists() {
            std::fs::create_dir_all(driver).expect("create placeholder driver dir");
        }
    }

    tauri_build::build()
}
