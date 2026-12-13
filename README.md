# OpenASHA

Stream Windows 11 audio directly to a pair of ASHA hearing aids over a supported Bluetooth Low Energy radio. OpenASHA captures application audio, encodes a separate channel for each ear and sends it through the PC's built-in adapter.

**[Download the Windows x64 preview](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.3-preview.1)** · [Install or upgrade](docs/setup.md) · [User guide](native/README.md) · [Troubleshooting](docs/troubleshooting.md)

> [!IMPORTANT]
> While OpenASHA listens, it takes exclusive control of the supported Bluetooth radio. A Bluetooth keyboard, mouse or controller using that radio will disconnect. Keep a touchscreen, built-in controls or a wired input device available. Pause media before stopping because sound may return to your speakers.

## Will it work on my PC?

The tested combination is a Windows 11 x64 handheld with a MediaTek MT7922 USB Bluetooth function and two Oticon Real 1 hearing aids. The [compatibility guide](docs/compatibility.md) lists the exact USB ID, driver requirements and limits. See the [validation record](native/VALIDATION.md) for hardware and package checks.

OpenASHA is a playback app. It uses Windows application loopback with the built-in speakers selected. It does not add an output device to Windows Sound or provide a hearing-aid microphone. Xbox mode means the Windows handheld experience. Retail Xbox consoles are outside this release.

## First listen

1. Download the MSI and its SHA-256 file from the release above. Verify the checksum using the [setup guide](docs/setup.md). The MSI installs for the current user. A portable ZIP is also available.
2. Open **OpenASHA Native → Help → Setup and recovery → Run checks**. If the radio service is missing, choose **Set up helper** and review the Windows administrator prompt.
3. Use **File → Copy saved pairs** if upgrading from 0.1.x, or **File → Add hearing aids** for a new set. Read the [migration steps](docs/setup.md#move-from-01x) before uninstalling the old app.
4. Leave the built-in speakers selected, pause any private audio and choose **Connect**. Play familiar audio quietly. Check each battery and use the volume slider to adjust sound.
5. Pause playback, select **Stop** and wait for Windows Bluetooth to return.

Upgrading from an earlier release? Select **Help → Setup and recovery → Set up helper** once to enable automatic Bluetooth recovery after an interrupted shutdown. The MSI updates the application separately.

## Everyday use

- Click the hearing-aid icon beside the clock for quick controls. Right-click for status, battery readings, playback controls and exit.
- Select **Settings → Open settings** to control sign-in, automatic connection, minimization and closing. See [Xbox mode startup](docs/setup.md#xbox-mode-startup) for the Windows setting that also needs to be enabled.
- Use **View → Device details** to see per-ear signal and delivery counters. [Troubleshooting](docs/troubleshooting.md) explains what they mean.
- **iPhone priority** can pause the selected phone over Apple Media Service. If it is unavailable at sign-in, use **Retry iPhone**. [Phone setup](native/README.md#iphone-priority) explains the limits.

## Project

The current implementation is written in Rust and C. The release includes the app, the radio helper and three text files. It needs no Python environment, .NET desktop runtime or external audio cable.

| For | Start here |
| --- | --- |
| Users | [Setup and migration](docs/setup.md) · [Controls and recovery](native/README.md) · [Compatibility](docs/compatibility.md) |
| Developers | [Build from source](docs/build.md) · [Architecture](docs/architecture.md) · [Development guide](native/DEVELOPMENT.md) |
| Contributors | [Contributing](CONTRIBUTING.md) · [Report a vulnerability](SECURITY.md) · [Changelog](CHANGELOG.md) |

The final Python and C# implementation is archived at [v0.1.3](https://github.com/rhematt/OpenASHA/tree/v0.1.3). Use that tag for older build instructions and maintenance utilities.

OpenASHA is distributed under the [MIT licence](LICENSE). The icon, codec and dependencies have [separate notices](THIRD_PARTY_NOTICES.md).
