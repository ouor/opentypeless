#!/usr/bin/env bash
# Runs inside the Dockerfile.linux image. Expects:
#   /src   - a clean copy of the repository (from git archive), read-only
#   /out   - output directory for bundles
#   /keys/updater.key - Tauri updater private key (read-only mount)
set -euo pipefail

# Build on the container filesystem: bind-mounted Windows folders are slow.
mkdir -p /build
cp -a /src/. /build/
cd /build
chmod +x .github/scripts/*.sh
export TAURI_SIGNING_PRIVATE_KEY=/keys/updater.key
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
export LINUXDEPLOY_EXCLUDED_LIBRARIES='libwayland-client.so*'

npm ci --ignore-scripts
./.github/scripts/prepare-linuxdeploy-wrapper.sh x86_64
rm -rf src-tauri/target/release/bundle
npx tauri build --ci -- --locked

bundle=src-tauri/target/release/bundle
mkdir -p /out
cp -v "$bundle"/deb/*.deb "$bundle"/rpm/*.rpm "$bundle"/appimage/*.AppImage /out/
cp -v "$bundle"/appimage/*.AppImage.sig /out/ 2>/dev/null || true
cp -v "$bundle"/deb/*.deb.sig "$bundle"/rpm/*.rpm.sig /out/ 2>/dev/null || true
