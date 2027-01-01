# Nazif (نظيف)

A personal cleaner app built with Tauri 2, for Mac and Windows. The Windows one is a test version.

## Download

[![Download for macOS](docs/download-mac.svg)](https://github.com/tamersolieman/nazif/releases/latest/download/Nazif.dmg)
[![Download for Windows](docs/download-windows.svg)](https://github.com/tamersolieman/nazif/releases/latest/download/Nazif-Windows-setup.exe)

Both buttons give the latest release.

- **Mac** (Apple silicon): open the DMG and drag Nazif to Applications. It is not notarized, so if macOS
  blocks it, choose Open Anyway in System Settings, Privacy & Security.
- **Windows**: a test version. Every section works, and it can stay by the clock when you close it (turn on
  Show by the clock in Settings). Files go to
  the Recycle Bin and can be restored from History. Uninstalling a program, clearing browsing traces and
  emptying the Recycle Bin cannot be undone. It is not signed, so if Windows warns you, choose More info,
  then Run anyway.

## Run it

```sh
npm install
npm test        # labels and the safe-delete engine, on a fake folder
npm run app     # build, sign and install to /Applications/Nazif.app
```

Signing uses the certificate named in `APPLE_SIGNING_IDENTITY` (default `Shush Local Dev`).
Keep the same certificate, or macOS will ask for Full Disk Access again.

## A new version

1. Put the new number in `package.json` and `src-tauri/Cargo.toml`.
2. Add the notes to `src/changelog.json` (Arabic and English) and `CHANGELOG.md`. `npm test` checks they agree.

The app can also announce a newer version. That is switched off until there is a public download page:
build with `NAZIF_UPDATE_URL` set to the https address of a file like
`{"version":"0.3.0","url":"https://example.com/download"}`. Copies built without it contact nothing,
so people only get notices if the version they installed was built with the address.

## Releasing

Attach both installers to every release, with exactly these names, or the download buttons break:
`Nazif.dmg` (`npx tauri build --bundles dmg`, signed as above) and `Nazif-Windows-setup.exe` (the
setup file from the Windows build on GitHub).
