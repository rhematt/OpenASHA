# OpenASHA

## Native preview

The `native/rust-c` branch contains the new [Windows app](native/README.md) and [build instructions](native/DEVELOPMENT.md). The playback, pairing, media control, service and installer code runs in Rust and C. The native build uses the original icon and project license. It has its own app folder, startup shortcut and saved sets.

**Bilateral playback verified on one Windows 11 handheld.** The listener heard a four-second melody in both Oticon Real 1 aids at 30% using the built-in MT7922 and the existing radio helper. See the [validation record](native/VALIDATION.md) for limitations. [v0.1.3](https://github.com/rhematt/OpenASHA/releases/tag/v0.1.3) remains available as the previous edition.

## Original Windows app

OpenASHA streams stereo Windows audio to paired Bluetooth hearing aids that implement Audio Streaming for Hearing Aids (ASHA). It captures the Windows application mix and sends a separate G.722 stream to each aid.

**v0.1.3 preview.** The supported hardware scope is narrow. Bilateral playback has been verified with Oticon Real 1 hearing aids and a MediaTek MT7922 USB Bluetooth function. Check [compatibility](docs/compatibility.md) before installing.

## Get started

1. Download `OpenASHA-Windows-x64.msi` and its SHA-256 checksum from [GitHub Releases](https://github.com/rhematt/OpenASHA/releases). A portable ZIP is also available.
2. Install 64-bit Python 3.11 and run the Windows setup wizard. Choose **Finish** to open OpenASHA. Follow [installation and first use](docs/setup.md) to prepare playback and approve the Bluetooth helper once.
3. Choose **Add hearing aids**, find your set and enter a name. Select **Connect** and start playback at a comfortable level.

OpenASHA uses the supported Bluetooth radio exclusively when scanning, pairing or streaming. Keep a wired keyboard or built-in controls available. **Stop** returns the radio to its Windows driver. Pause media before stopping because Windows can resume playback through the speakers.

## Quick controls

Click the OpenASHA icon in the Windows notification area to check both batteries, adjust volume, mute playback or release the aids to a phone. Choose the hearing aid name to open the dashboard. [Icon colours and controls](docs/setup.md#notification-area).

![Quick controls showing example battery readings and stereo audio levels](docs/quick-controls.png)

## What works

- Stereo playback using saved, encrypted pairings.
- Multiple saved hearing-aid sets, with custom names and removal from OpenASHA.
- Stream volume, mute and left and right battery readings when the aids expose supported battery data.
- Background playback from the Windows notification area. Choose the dashboard, tray or manual launch under **Settings → At sign-in**. For hands-free [Xbox mode](docs/setup.md#launch-in-xbox-mode), enable **Connect on startup** for your saved set.

ASHA carries playback audio only. Calls and game chat can use your existing Windows microphone. OpenASHA uses Windows loopback capture and does not add a playback device to Sound settings. Some protected audio or apps with separate routing may be unavailable. Start with the [compatibility guide](docs/compatibility.md).

## Project guides

| Guide | Covers |
| --- | --- |
| [Installation and first use](docs/setup.md) | Setup, pairing, saved sets, Xbox mode and uninstall |
| [Troubleshooting](docs/troubleshooting.md) | Connection failures, quiet audio and restoring Bluetooth |
| [Architecture](docs/architecture.md) | Audio pipeline, radio ownership and pairing storage |
| [Building from source](docs/build.md) | Toolchain, dependencies and release packaging |
| [Contributing](CONTRIBUTING.md) | Reporting problems and submitting changes |
| [Security](SECURITY.md) | Privileged helper, log handling and private disclosure |
| [Changelog](CHANGELOG.md) | Changes by release |

OpenASHA source is available under the [MIT License](LICENSE). See the [third-party notices](THIRD_PARTY_NOTICES.md) and [application icon attribution](assets/NOTICE.md).
