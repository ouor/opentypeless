# Builds the Linux x86_64 release bundles in Docker (Ubuntu 22.04) from the
# committed HEAD and copies them to release-out/linux.
param(
  [string]$KeyPath = "$env:USERPROFILE\.tauri\opentypeless-fork.key"
)
$ErrorActionPreference = 'Stop'
$root = (git rev-parse --show-toplevel)
$here = Join-Path $root 'scripts/release-local'
$work = Join-Path $root 'release-out/linux-src'
$out = Join-Path $root 'release-out/linux'

if (-not (Test-Path $KeyPath)) { throw "Updater key not found: $KeyPath" }
if (git -C $root status --porcelain) { Write-Warning 'Working tree is dirty; building committed HEAD only.' }

Remove-Item -Recurse -Force $work, $out -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $work, $out | Out-Null
git -C $root archive --format=tar HEAD | tar -x -C $work
Copy-Item (Join-Path $here 'build-linux-in-container.sh') (Join-Path $work 'build-linux-in-container.sh')

docker build -t opentypeless-linux-build -f (Join-Path $here 'Dockerfile.linux') $here
if ($LASTEXITCODE) { throw 'docker build failed' }

docker run --rm `
  -e TAURI_SIGNING_PRIVATE_KEY_PASSWORD=$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD `
  -v "${work}:/src:ro" -v "${out}:/out" -v "${KeyPath}:/keys/updater.key:ro" `
  -v opentypeless-cargo-registry:/usr/local/cargo/registry `
  -v opentypeless-linux-target:/build/src-tauri/target `
  opentypeless-linux-build bash /src/build-linux-in-container.sh
if ($LASTEXITCODE) { throw 'Linux build failed' }
Get-ChildItem $out
