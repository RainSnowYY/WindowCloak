# WindowCloak

Turn any Windows window into a sheet of tracing paper: translucent, always on top, and click-through, so you can follow a reference image, formula, or document without switching back and forth.

[![Latest release](https://img.shields.io/github/v/release/RainSnowYY/WindowCloak)](https://github.com/RainSnowYY/WindowCloak/releases/latest)
![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

The back side button cloaks the focused window; the forward side button switches windows. One `WindowCloak.exe`, **160 KB**, offline.

[中文说明](README_ZH.md)

![WindowCloak demo](assets/demo.gif)

## Install

In PowerShell:

```powershell
irm https://raw.githubusercontent.com/RainSnowYY/WindowCloak/main/install.ps1 | iex
```

That downloads the latest release, installs it to `%LOCALAPPDATA%\Programs\WindowCloak`, adds a Start Menu shortcut, and launches the tray app. Run the same command again to update. Your `cloak.cfg` is kept.

Start with Windows:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/RainSnowYY/WindowCloak/main/install.ps1))) -Startup
```

Uninstall (settings stay unless you add `-Purge`):

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/RainSnowYY/WindowCloak/main/install.ps1))) -Uninstall
```

Alternatively, **[download WindowCloak.exe](https://github.com/RainSnowYY/WindowCloak/releases/latest/download/WindowCloak.exe)** and run it.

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

Needs Windows 10 or 11. No account. After the first launch the app works offline. Settings are saved next to the exe as `cloak.cfg`.

## Build

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

## License

[MIT](LICENSE)

## More tiny Windows tools by me

- [Taskbar Neon Cat](https://github.com/RainSnowYY/taskbar-neon-cat): A tiny purple pixel cat that lives on your Windows taskbar and changes pose as your local coding agents work.
- [TaskbarWeather](https://github.com/RainSnowYY/taskbar-weather): A tiny animated four-season world on your Windows taskbar: snowmen, sakura, rain, and autumn leaves.
