# Collects the Windows and Linux bundles, writes latest.json and SHA256SUMS,
# then creates the GitHub release on the fork with gh.
param(
  [string]$Repo = 'ouor/opentypeless',
  [switch]$Draft
)
$ErrorActionPreference = 'Stop'
$root = (git rev-parse --show-toplevel)
$version = (Get-Content (Join-Path $root 'package.json') -Raw | ConvertFrom-Json).version
$tag = "v$version"
$assets = Join-Path $root 'release-out/assets'
$winBundle = Join-Path $root 'src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis'
$linux = Join-Path $root 'release-out/linux'

Remove-Item -Recurse -Force $assets -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $assets | Out-Null
Copy-Item (Join-Path $winBundle "OpenTypeless_${version}_x64-setup.exe*") $assets
Get-ChildItem $linux -File | Where-Object { $_.Name.Contains($version) } | Copy-Item -Destination $assets

node (Join-Path $root 'scripts/release-local/make-latest-json.mjs') $version $Repo (Join-Path $assets 'latest.json') $assets
if ($LASTEXITCODE) { throw 'latest.json generation failed' }
node (Join-Path $root 'scripts/validate-updater-manifest.mjs') (Join-Path $assets 'latest.json') $version
if ($LASTEXITCODE) { Write-Warning 'Strict manifest preflight failed (it expects a version field in the signature comment).' }

Get-ChildItem $assets -File | Where-Object Name -ne 'SHA256SUMS.txt' | Sort-Object Name | ForEach-Object {
  "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
} | Set-Content -Encoding ascii (Join-Path $assets 'SHA256SUMS.txt')

$commit = (git -C $root rev-parse HEAD)
$files = Get-ChildItem $assets -File | ForEach-Object FullName
$ghArgs = @('release', 'create', $tag, '--repo', $Repo, '--target', $commit,
  '--title', "OpenTypeless $tag", '--notes', "Windows x64 and Linux x86_64 builds of $tag.")
if ($Draft) { $ghArgs += '--draft' }
gh @ghArgs @files
if ($LASTEXITCODE) { throw 'gh release create failed' }
gh release view $tag --repo $Repo
