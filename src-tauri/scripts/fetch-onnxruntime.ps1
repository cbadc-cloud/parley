# Fetch the ONNX Runtime DLL used by the audio speaker-diarization feature —
# the Windows counterpart of fetch-onnxruntime.sh.
#
# It is loaded at runtime via ORT_DYLIB_PATH (ort `load-dynamic`), so it is NOT
# linked at build time. The DLLs are intentionally not committed to git — run
# this once for local `tauri dev`, and in CI before `tauri build` so they get
# bundled into the installer.
#
# tauri.conf.json bundles these via bundle.resources -> onnxruntime/*.dll
#
# Usage:  pwsh -File src-tauri/scripts/fetch-onnxruntime.ps1

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# Kept in lockstep with fetch-onnxruntime.sh so both platforms run the same
# runtime version against the same CAM++ model.
$Version = '1.22.0'
$DestDir = Join-Path (Split-Path -Parent $PSScriptRoot) 'onnxruntime'
$Dest = Join-Path $DestDir 'onnxruntime.dll'

New-Item -ItemType Directory -Force -Path $DestDir | Out-Null

if (Test-Path $Dest) {
    Write-Host "onnxruntime.dll already present: $Dest"
    exit 0
}

$Tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("ort-" + [System.Guid]::NewGuid().ToString())
New-Item -ItemType Directory -Force -Path $Tmp | Out-Null

try {
    $Url = "https://github.com/microsoft/onnxruntime/releases/download/v$Version/onnxruntime-win-x64-$Version.zip"
    Write-Host "Downloading $Url"
    $Zip = Join-Path $Tmp 'ort.zip'
    # TLS 1.2 explicitly: Windows PowerShell 5.1 still defaults to SSL3/TLS1.0.
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Invoke-WebRequest -Uri $Url -OutFile $Zip -UseBasicParsing

    Expand-Archive -Path $Zip -DestinationPath $Tmp -Force
    $LibDir = Join-Path $Tmp "onnxruntime-win-x64-$Version\lib"

    Copy-Item (Join-Path $LibDir 'onnxruntime.dll') $Dest -Force

    # onnxruntime.dll resolves this by name from its own directory. It is absent
    # from some builds, so copy it only when present rather than hard-failing.
    $Providers = Join-Path $LibDir 'onnxruntime_providers_shared.dll'
    if (Test-Path $Providers) {
        Copy-Item $Providers (Join-Path $DestDir 'onnxruntime_providers_shared.dll') -Force
    }

    Write-Host "Installed ONNX Runtime -> $Dest"
    Get-ChildItem $DestDir | Format-Table Name, Length
}
finally {
    Remove-Item -Recurse -Force $Tmp -ErrorAction SilentlyContinue
}
