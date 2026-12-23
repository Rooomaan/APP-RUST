# MRS Browser

MRS Browser is a lightweight Windows browser shell built with Rust, Tauri 2, Svelte and the Windows WebView2 runtime.

## Performance goals

- Reuse the WebView2 runtime installed on Windows instead of bundling a separate Chromium browser.
- No Electron, Node.js runtime in the installed app, telemetry, news feed, background sync or animated effects.
- Keep the browser chrome small and redraw-driven.
- Create webviews only for tabs that the user opens.
- Keep the native layer small and avoid unnecessary background services.

## Current prototype

- Multiple tabs using Tauri's child-WebView API.
- Google is the only search engine and the default home page.
- Address bar accepts URLs or search terms.
- Back, forward and reload controls.
- Keyboard shortcuts: Ctrl+L, Ctrl+T, Ctrl+W, Ctrl+R, Ctrl+Tab, Alt+Left and Alt+Right.
- Persistent WebView2 profile handled by the system runtime.

This is an early prototype. Download management, bookmarks, history UI, password management, ad blocking and advanced privacy controls are not implemented yet.

## Build

Install Node.js 22 and stable Rust, then:

```powershell
npm install
npm run tauri build
```

The Windows bundle targets NSIS (.exe) and MSI installers.