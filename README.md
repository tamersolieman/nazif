# Nazif (نظيف)

A personal cleaner app built with Tauri 2, for Mac and Windows. The Windows one is a test version.

## Download

[![Download for macOS](docs/download-mac.svg)](https://github.com/tamersolieman/nazif/releases/download/v0.5.0/Nazif-0.5.0.dmg)
[![Download for Windows](docs/download-windows.svg)](https://github.com/tamersolieman/nazif/releases/download/v0.5.0/Nazif-0.5.0-Windows-setup.exe)

Both buttons give the latest release, and the file name says which version it is.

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

## Windows

Screens are shared. `src-tauri/src/shared` is built everywhere, `mac` and `win` only on their own
system. Labels that name Mac things are replaced by `src/locales/windows.*.json`, and
`tauri.windows.conf.json` sets the window and installer. Windows has its own removal engine in `src-tauri/src/win`: protected folders, the Recycle Bin
(an item Windows would delete for good is left where it is), the same history and restore. Every section works. Organize and
Space use the same journal and screens as the Mac; what differs is in `win/organize_os.rs` and
`win/lens.rs`. Programs are removed only by their own uninstallers (`win/apps.rs`), updates come
from winget, and the only things deleted for good are the Recycle Bin and chosen browsing traces.
The icon by the clock is in `win/tray.rs`; with it on, closing the window only hides it.
A screen smaller than 1100 by 720 gets the same layout drawn smaller, and on a PC with four threads or
fewer the background holds still.

GitHub builds the installer, installs it and tries it (`.github/workflows/windows.yml`); the
installer and screenshots are in the run's `nazif-windows` download. Windows will warn about an
unknown publisher: More info, then Run anyway. To see the Windows screens in a browser, run
`npm run dev` and add `?os=windows` to the address.

## A new version

1. Put the new number in `package.json` and `src-tauri/Cargo.toml`.
2. Add the notes to `src/changelog.json` (Arabic and English) and `CHANGELOG.md`. `npm test` checks they agree.

The app can also announce a newer version. That is switched off until there is a public download page:
build with `NAZIF_UPDATE_URL` set to the https address of a file like
`{"version":"0.3.0","url":"https://example.com/download"}`. Copies built without it contact nothing,
so people only get notices if the version they installed was built with the address.

## Releasing

Always release with the script, from a committed tree:

```sh
scripts/release.sh notes.md <Mac .dmg> <Windows setup .exe> [Nazif-x.y.z.zip]
```

Build the DMG with `npx tauri build --bundles dmg` (signed as above) and take the setup file from the
Windows build on GitHub. The script names them `Nazif-x.y.z.dmg` and `Nazif-x.y.z-Windows-setup.exe`,
publishes the release, points the two download buttons at those files and pushes to `main`.
