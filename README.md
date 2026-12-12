<div align="center">

![Voltra](docs/voltra.svg)

![Built with Rust](https://img.shields.io/badge/Built_with-Rust-FFAA54?style=flat-square&logo=rust&logoColor=white)
![Observed RAM usage](https://img.shields.io/badge/Observed_RAM-~3_MB-FFD34E?style=flat-square)

**A lightweight Windows taskbar app built with Rust.**

Voltra used about **3 MB of RAM** when measured on the developer's PC. Memory use can vary by system and connected devices.

[![Download ZIP](https://img.shields.io/badge/Download_ZIP-FFD34E?style=for-the-badge&logoColor=black)](https://github.com/yug33n/Voltra/releases/download/v0.1.0/Voltra-0.1.0-windows-x64.zip)
[![Download RAR](https://img.shields.io/badge/Download_RAR-303442?style=for-the-badge)](https://github.com/yug33n/Voltra/releases/download/v0.1.0/Voltra-0.1.0-windows-x64.rar)

**Windows 10 & 11 · x64 · Portable · GPL-3.0-or-later**

</div>

## Project

Voltra is an independent open-source project created and maintained by **Dmitry**.

- **Repository:** [github.com/yug33n/Voltra](https://github.com/yug33n/Voltra)
- **Author:** [github.com/yug33n](https://github.com/yug33n)
- **Issues and questions:** [open an issue](https://github.com/yug33n/Voltra/issues) or contact the author through GitHub

## Battery levels at a glance

Voltra shows the battery levels of your wireless devices next to the Windows system tray. Each device has its own icon and percentage. Click the widget to see device names and battery levels together.

- **Multiple devices.** Keep your mouse, keyboard and headphones in view. When space runs out, `+N` shows how many more devices are in the list.
- **Battery alerts at a glance.** Low levels change color at 15% or below. Charging gets a separate highlight when the device reports it.
- **A clean taskbar.** Your laptop battery stays in the device list so it does not duplicate the Windows battery icon.

## Get started

1. Download either archive from [Releases](https://github.com/yug33n/Voltra/releases).
2. Extract it to a folder you plan to keep. Run **Voltra.exe**.
3. Right-click the tray icon to change settings. If the icon is hidden, open the tray overflow menu.

## Tray controls

| Control | What it does |
| --- | --- |
| Open | Shows the device list |
| Refresh | Requests a battery check now |
| Refresh interval | Checks every 5, 15, 30 or 60 seconds. The default is 30 seconds |
| Start with Windows | Launches Voltra when you sign in. Off by default |
| Show taskbar widget | Toggles the indicators while keeping the tray icon available |
| Highlight charging | Toggles the charging color |
| Exit | Closes Voltra |

Settings are stored in `%APPDATA%\Voltra\settings.conf`. If you move the executable, turn startup off and back on to update its path.

## Device support

Voltra reads battery data over Bluetooth, Bluetooth LE and supported USB wireless receivers. Support depends on the device model, firmware and connection type. A connected headset may work for audio without reporting its battery level. In that case, Voltra shows `?` in the widget and `unknown` in the list.

## Performance

Voltra is written in Rust and designed to stay lightweight while running in the background. In one measurement on the developer's PC, the application used about **3 MB of RAM**. Actual memory use can vary depending on Windows, connected devices and the selected refresh interval.

## Privacy

Voltra works locally on your computer. It does not require an account, collect analytics or send connected-device information to external services. Device data is used only to update the local taskbar widget and device list.

## Build from source

Use stable Rust with the x64 MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK.

```powershell
cargo build --release --locked -p voltra-app
cargo test --workspace
```

The executable is written to `target\release\voltra-app.exe`.

## License

Voltra is released under [GPL-3.0-or-later](LICENSE). Third-party licenses and attribution notices are available in [Third-Party Notices].
