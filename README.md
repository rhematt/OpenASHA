# <img src="assets/OpenASHA.ico" width="32" height="32" alt=""> OpenASHA

Stream Windows 11 audio directly to a pair of ASHA hearing aids. OpenASHA captures application sound and sends a separate channel to each ear over Bluetooth Low Energy. The PC needs no phone connection or audio cable.

[Check compatibility](docs/compatibility.md) · [Install or upgrade](docs/setup.md) · [Troubleshooting](docs/troubleshooting.md) · [Build from source](docs/build.md)

> [!IMPORTANT]
> **Check the radio before installing.** The preview supports Windows 11 x64 and one MediaTek MT7922 Bluetooth function, `USB\VID_0489&PID_E0F5&MI_00`. Check **Device Manager → Bluetooth → Properties → Details → Hardware Ids**. Listening, scanning and pairing disconnect other Bluetooth devices on that radio. Keep a touchscreen, built-in controls or a wired input device available.

The [listening trials](native/VALIDATION.md) used Oticon Real 1 hearing aids. Other models are unverified. Leave the built-in speakers selected in Windows Sound. OpenASHA mutes them while listening and restores their previous mute state when you stop. It adds no playback endpoint or microphone. For voice chat, select a separate microphone.

## Download the unstable Windows preview

**Testing requested.** This unsigned prerelease needs real-world testing with hearing aids. Keep the [previous preview](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.3-preview.1) available for rollback. The dashboard requires [Microsoft Edge WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).

**[v0.2.7-preview.1](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.7-preview.1)** · [Setup for this release](https://github.com/rhematt/OpenASHA/blob/v0.2.7-preview.1/docs/setup.md) · [Controls for this release](https://github.com/rhematt/OpenASHA/blob/v0.2.7-preview.1/native/README.md)

| Package | Best for | Integrity |
| --- | --- | --- |
| [Windows x64 MSI](https://github.com/rhematt/OpenASHA/releases/download/v0.2.7-preview.1/OpenASHA-Native-x64.msi) | Install for your account with a Start menu shortcut | [MSI SHA-256](https://github.com/rhematt/OpenASHA/releases/download/v0.2.7-preview.1/OpenASHA-Native-x64.msi.sha256) |
| [Portable ZIP](https://github.com/rhematt/OpenASHA/releases/download/v0.2.7-preview.1/OpenASHA-Native-x64.zip) | Run from a writable folder | [ZIP SHA-256](https://github.com/rhematt/OpenASHA/releases/download/v0.2.7-preview.1/OpenASHA-Native-x64.zip.sha256) |

[Check the checksum](docs/setup.md#verify-the-download) before opening either file. The radio helper requires administrator approval under the same Windows account.

### First listen

1. Open **OpenASHA Native → Help → Setup and recovery → Run checks**. Use **Set up helper** for a missing or outdated service.
2. Choose **File → Add hearing aids** for a new set. If upgrading from 0.1.x, [copy your saved pairs](docs/setup.md#move-from-01x) before removing the old app.
3. Pause other sources, choose **Connect** and play familiar audio at low volume. Check both ears.
4. **Pause media before pressing Stop.** Sound may return to your speakers. Wait for Windows Bluetooth to return.

## Playback and audio sources

Use the [Fluent dashboard](native/README.md) to adjust volume and check each battery. **Settings → Audio sources** controls when Windows takes over playback and whether to pause a paired player.

![Fluent playback dashboard showing example battery levels and controls for both hearing aids](docs/playback.png)

*OpenASHA 0.2.7 preview 1 with simulated readings.*

Direct playback works independently of the phone. If another device is using the aids, pause it before playing on Windows. The optional remote can request Pause on one selected device through Apple Media Service or, experimentally, Generic Media Control Service. Playback priority depends on the aids and the other player.

| Task | Guide |
| --- | --- |
| Start automatically on a Windows handheld | [Xbox mode startup](docs/setup.md#xbox-mode-startup) |
| Switch between the PC and another device | [Audio sources](native/README.md#audio-sources) |
| Recover Bluetooth or diagnose silence | [Troubleshooting](docs/troubleshooting.md) |
| Understand the audio path | [Architecture](docs/architecture.md) · [Hardware validation](native/VALIDATION.md) |
| Build or contribute | [Build guide](docs/build.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md) |
| Report a problem | [Issues](https://github.com/rhematt/OpenASHA/issues) · [Private security reports](SECURITY.md) |

Xbox mode refers to Windows 11 on a handheld. There is no retail Xbox console package. The former Python and C# implementation is archived at [v0.1.3](https://github.com/rhematt/OpenASHA/tree/v0.1.3).

OpenASHA uses the [MIT licence](LICENSE). The icon, codec and dependencies have [separate notices](THIRD_PARTY_NOTICES.md).
