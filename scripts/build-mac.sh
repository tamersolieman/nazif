#!/bin/sh
# Builds Nazif.app signed with a fixed certificate, so macOS keeps Full Disk Access after a rebuild.
set -e
cd "$(dirname "$0")/.."
export APPLE_SIGNING_IDENTITY="${APPLE_SIGNING_IDENTITY:-Shush Local Dev}"
npx tauri build --bundles app
# Install to a fixed place so the permission and the Dock icon point at the same app.
mkdir -p "$HOME/Applications"
ditto src-tauri/target/release/bundle/macos/Nazif.app "$HOME/Applications/Nazif.app"
