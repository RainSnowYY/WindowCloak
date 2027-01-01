# WindowCloak

Turn the focused window into a sheet of tracing paper.

It stays on top, goes translucent, and lets clicks pass through to the window underneath. A second side button switches windows. One `WindowCloak.exe`, **295 KB**, offline.

[中文说明](README_ZH.md)

![WindowCloak demo](assets/demo.gif)

## What it does

- **Back side button** — cloak the focused window: always on top, see-through, click-through
- **Forward side button** — switch to the next window
- **Alt + mouse wheel** — change how clear the cloaked window is
- **Left-click tray icon** — restore the cloaked window
- **Right-click tray icon** — opacity presets, custom hotkeys, startup, quit

The default cloak strength is 45%. You can take it from 15% to 95%.

## Download

1. Open [Releases](https://github.com/RainSnowYY/WindowCloak/releases) and download `WindowCloak.exe`.
2. Run it. A tray icon appears.
3. Focus a window and press the back side button.

Windows may show a SmartScreen prompt because the file is unsigned. Choose **More info**, then **Run anyway**.

Needs Windows 10 or 11. No installer, no account, no network. Settings are saved next to the exe as `cloak.cfg`.

## Build

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

## License

[MIT](LICENSE)
