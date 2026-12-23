# MRS Browser

MRS Browser is a lightweight Windows browser shell built with Rust, Tauri 2, Svelte and the Windows WebView2 runtime.

## Performance goals

- Reuse the WebView2 runtime installed on Windows instead of bundling a separate Chromium browser.
- No Electron, Node.js runtime in the installed app, telemetry, news feed, background sync or animated effects.
- Keep the browser chrome small and redraw-driven.
- Create webviews only for tabs that the user opens.
- Keep the native layer small and avoid unnecessary background services.

## Current features

- Multi-tab browsing through Tauri child WebViews backed by the installed Windows WebView2 runtime.
- Google search and Google home page; direct HTTP and HTTPS navigation.
- Address bar, back, forward, reload and home controls.
- Persistent favorites with a dedicated favorites bar and a manager for renaming, reordering and removing entries.
- Searchable local browsing history (up to 500 recent unique URLs), with one-click reopening, per-entry removal and clear-history control.
- Explicit site-data cleanup for open tabs, clearing site cookies/storage/cache and the local history/closed-tab lists after confirmation.
- Session restore for up to 12 tabs after restarting the application, including the previously selected tab. Restored session, favorites, history and recently closed entries are checked to accept only valid HTTP(S) URLs.
- Recently closed tabs are persisted and can be reopened after restarting the application.
- Keyboard shortcuts: Ctrl+L, Ctrl+T, Ctrl+W, Ctrl+R, Ctrl+D, Ctrl+H, Ctrl+Shift+O, Ctrl+Shift+T, Ctrl+Shift+Delete (clear site data), Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+1..9, Alt+Left and Alt+Right.
- No Electron, bundled Chromium, telemetry, news feed, background sync or animated web content in the browser chrome.

## Known limitations

This is still an early browser shell, not yet a full replacement for Chrome or Firefox. Download management, private windows with isolated profiles, password storage, extension support, per-site permissions, advanced tracking protection and cloud bookmark sync still need dedicated implementation and testing. History and session data are currently stored locally in the browser UI's WebView storage; they are not encrypted.


## Build

Install Node.js 22 and stable Rust, then:

```powershell
npm install
npm run tauri build
```

The Windows bundle targets NSIS (.exe) and MSI installers.