# Orie for Windows

Orie shows Oriel's own interface (`src/ui`) in a WebView2 that fills the window, with one WebView2 per tab placed over the page card. The Rust side answers the interface through `ui/bridge.js`. Its profile and startup log live under `%LOCALAPPDATA%\Orie`, apart from Oriel's.

Working: tabs (open, switch, close), the address field, back, forward, reload, window buttons, moving and resizing, and Ctrl+L, Ctrl+T, Ctrl+W, Ctrl+R, F5, Alt+Left and Alt+Right.

Differences for now: while the address field is up over a page, the page is put away, because there is no overlay view yet. Everything else is listed in `PARITY.md`. Ad and tracker blocking is not there yet, so pages load unfiltered.

`cargo run --example host` answers the interface's requests on any OS, for trying it in a plain browser.

Build on Windows with:

```powershell
npm ci --ignore-scripts
npx vite build
cargo test --manifest-path rust/Cargo.toml --target x86_64-pc-windows-msvc
cargo build --release --manifest-path rust/Cargo.toml --target x86_64-pc-windows-msvc
Push-Location rust
makensis /V3 /DAPP_VERSION=0.1.0 installer.nsi
Pop-Location
```
