# Voltra

Voltra is a lightweight Windows utility that shows the battery level of wireless devices directly on the taskbar.

The application is designed for mice, keyboards, headsets, gamepads and other supported wireless devices. It works locally, does not require an account and does not use telemetry.

## Features

- Battery levels for supported wireless devices.
- Transparent taskbar indicators.
- System tray fallback.
- Support for multiple monitors.
- Charging and low-battery indicators.
- Compact device menu.
- Optional battery history.
- Windows notifications.
- Custom device names and display settings.
- English and Russian interface.

## Requirements

- Windows 10 or Windows 11.
- Windows x64.
- Rust stable for development.
- Visual Studio Build Tools with the Windows SDK.

## Development

The project is being developed as a native Windows application. Device access and system integration are kept separate from the user interface so that supported device protocols can be tested independently.

Typical development commands:

```powershell
cargo fmt --all
cargo check --workspace
cargo test --workspace
```

## Privacy

Voltra processes device information locally. It does not collect analytics, advertise products or send the list of connected devices to external services.

## License

License information and notices for incorporated open-source components are provided with the source distribution.
