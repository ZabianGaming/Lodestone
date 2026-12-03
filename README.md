# Lodestone

A Windows desktop app for keeping magnet links long-term: an icon grid with
folders, uploaded icons, and a plain-file library folder you can keep in cloud
storage.

## Run it

Build the standalone app (first build takes a few minutes):

```
npm install
npm run build:exe
```

This creates `Lodestone.exe` in this folder. It runs on its own — no Node or
dev server needed — and can be moved anywhere. Your library and settings live
outside the exe, so replacing it with a newer build loses nothing. Close
Lodestone before rebuilding.

## Develop

```
npm run tauri dev     # run with hot reload
npm test              # front-end tests
cargo test --manifest-path src-tauri/Cargo.toml   # Rust tests
```

Requires Node 22+, Rust 1.90+, and WebView2 (included with Windows 11).
