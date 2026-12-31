# Nazif (نظيف)

A personal Mac cleaner app built with Tauri 2. Mac first, Windows later.

## Run it

```sh
npm install
npm test        # labels and the safe-delete engine, on a fake folder
npm run app     # build, sign and install to ~/Applications/Nazif.app
```

Signing uses the certificate named in `APPLE_SIGNING_IDENTITY` (default `Shush Local Dev`).
Keep the same certificate, or macOS will ask for Full Disk Access again.
