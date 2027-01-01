# Nazif (نظيف)

A personal cleaner app built with Tauri 2, for Mac, with a Windows version on the way.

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
The icon by the clock is not built yet.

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
