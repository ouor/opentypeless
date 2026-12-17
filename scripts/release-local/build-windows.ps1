# Builds the signed-for-updater Windows x64 NSIS installer.
param(
  [string]$KeyPath = "$env:USERPROFILE\.tauri\opentypeless-fork.key"
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $KeyPath)) { throw "Updater key not found: $KeyPath" }
$env:TAURI_SIGNING_PRIVATE_KEY = $KeyPath
if (-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) { $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = '' }
Push-Location (git rev-parse --show-toplevel)
try {
  npx tauri build --target x86_64-pc-windows-msvc --bundles nsis --ci -- --locked
  if ($LASTEXITCODE) { throw 'Windows build failed' }
  Get-ChildItem src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis
} finally {
  Pop-Location
}
