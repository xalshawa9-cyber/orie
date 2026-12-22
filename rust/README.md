# Orie for Windows

Milestone 1 is a separate native Win32 window with a typeable address field and one WebView2 page. Its profile and startup log live under `%LOCALAPPDATA%\Orie`; it uses a distinct `Orie` app ID and single-instance mutex. Startup timings are appended to `%LOCALAPPDATA%\Orie\logs\startup.log`.

The address field stays in the native chrome above the WebView2 viewport, which starts below the 64-pixel header. Parent-window painting cannot cover WebView2, so future menus and suggestions that must cross the page boundary should use short-lived owned `WS_POPUP` windows positioned above the page, rather than painting overlays in the parent. Milestone 1 does not add those menus.

WebView2 does not provide Oriel's Chrome extension compatibility or Chrome Web Store installation; this port intentionally omits extensions. Browser chrome, tabs, history, bookmarks, downloads, and session behavior also have to be implemented by Orie rather than supplied by WebView2. Those behaviors are outside milestone 1.

The runtime is checked at app launch and by the per-user installer. The app does not set itself as the default browser. The installer writes only Orie-specific files and per-user registry entries.

Milestone 1 does not yet include ad or tracker blocking, so user-requested navigation is currently unfiltered. The final no-request-before-filter-ready guarantee is not met until blocking is implemented and navigation is gated on its readiness.

Build on Windows with:

```powershell
cargo test --manifest-path rust/Cargo.toml --target x86_64-pc-windows-msvc
cargo build --release --manifest-path rust/Cargo.toml --target x86_64-pc-windows-msvc
Push-Location rust
makensis /V3 /DAPP_VERSION=0.1.0 installer.nsi
Pop-Location
```
