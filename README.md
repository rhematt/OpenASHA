# OpenASHA

OpenASHA streams stereo Windows audio to paired Bluetooth hearing aids that implement Audio Streaming for Hearing Aids (ASHA). It captures the Windows application mix and sends a separate G.722 stream to each aid.

**v0.1.0 preview.** The supported hardware scope is narrow. Bilateral playback has been verified with Oticon Real 1 hearing aids and a MediaTek MT7922 USB Bluetooth function. Check [compatibility](docs/compatibility.md) before installing.

## Get started

1. Download `OpenASHA-Windows-x64.msi` and its SHA-256 checksum from [GitHub Releases](https://github.com/rhematt/OpenASHA/releases). A portable ZIP is also available.
2. Install OpenASHA and launch it from the Start menu. Follow [installation and first use](docs/setup.md) to prepare the app and install the Bluetooth helper. The Bluetooth helper requires one-time administrator approval.
3. Choose **Add hearing aids**, find your set and enter a name. Select **Connect** and start playback at a comfortable level.

OpenASHA uses the supported Bluetooth radio exclusively when scanning, pairing or streaming. Keep a wired keyboard or built-in controls available. **Stop** returns the radio to its Windows driver. Pause media before stopping because Windows can resume playback through the speakers.

## What works

- Stereo playback using saved, encrypted pairings.
- Multiple saved hearing-aid sets, with custom names and removal from OpenASHA.
- Stream volume, mute and left and right battery readings when the aids expose supported battery data.
- Background playback from the Windows notification area. The installer adds a sign-in shortcut that starts the app in the tray. You choose when to connect.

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
