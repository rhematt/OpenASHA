![OpenASHA — Windows audio for hearing aids](assets/openasha-banner.png)

# Paired in Bluetooth. Missing from Sound.

On your phone, a video plays straight into your hearing aids. On your PC, the same video plays out loud to everyone in the room. Windows lists both hearing aids under Bluetooth. Open the list of sound outputs and neither is there.

**Why should you have to replace a perfectly good pair of hearing aids just to hear your computer?**

OpenASHA streams Windows 11 audio straight to compatible hearing aids over the PC’s built-in Bluetooth radio. We’ve heard it work in both ears on a Windows handheld with Oticon Real 1 aids, without a phone or extra transmitter.

The biggest limitation today is that **other Bluetooth devices on the same radio disconnect while you listen**.

[Check compatibility](docs/compatibility.md) · [Try the preview](#try-the-preview) · [Help us share the radio](docs/windows-audio.md#what-would-count-as-a-fix)

## Why phones got there first

[Made for iPhone hearing aids were available in 2014](https://www.gn.com/-/media/Files/Financial-Download-Center/2019/Annual-Report-2018/GN-Annual-Report-2018.pdf#page=6). In 2019, [Google, GN Hearing and Cochlear brought direct streaming to Android](https://www.gn.com/newsroom/news/2019/august/direct-streaming-to-people-with-hearing-loss) with **Audio Streaming for Hearing Aids (ASHA)**.

Both approaches were already in use when the Bluetooth SIG [completed LE Audio in 2022](https://www.bluetooth.com/press/completion-le-audio/). Microsoft [announced Windows 11 hearing aid support in 2023](https://blogs.windows.com/windows-insider/2023/10/18/announcing-windows-11-insider-preview-build-25977-canary-channel/) using that newer standard. It gives manufacturers a common way to support playback and calls across different devices.

The catch is that **both ends have to support LE Audio**. ASHA uses Bluetooth Low Energy too, but it sends sound differently. Even a brand-new PC with LE Audio can leave you in exactly the same position if your hearing aids support ASHA or Made for iPhone but lack LE Audio.

Microsoft [documents that gap](https://support.microsoft.com/en-us/accessibility/windows/using-hearing-devices-with-your-windows-11-pc). We couldn’t find a public explanation for its decision to leave ASHA out.

## Where Microsoft’s Bluetooth stack falls short

**Windows could read the audio ports on both aids, but we couldn’t open them through the Windows Bluetooth stack.**

We used the Bluetooth Generic Attribute Profile (GATT) to ask each aid which ear it belonged to and where to send the sound. Both answered. Playing audio takes another step.

![On the test PC, Windows could read both audio ports over GATT. OpenASHA could not open ASHA’s LE L2CAP audio channels through the Windows stack.](assets/windows-asha-gap.svg)

Bluetooth uses **L2CAP** (Logical Link Control and Adaptation Protocol) to carry several streams of data over one connection. [ASHA](https://source.android.com/docs/core/connect/bluetooth/asha) needs a dedicated **LE credit-based connection-oriented channel (CoC)** to each ear. Each aid grants credits to tell the PC how many more packets it can accept.

[Microsoft documents L2CAP for Windows driver developers](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/creating-a-l2cap-client-connection-to-a-remote-device). None of the [Windows interfaces we tested](docs/windows-audio.md#where-the-windows-path-stopped) let OpenASHA open those two channels while Windows kept control of the radio.

## The part we solved

OpenASHA runs its own Bluetooth stack on the same hardware. It opens both L2CAP channels, captures sound from Windows apps and mutes the speakers. Every 20 milliseconds it sends a frame to each ear with the same sequence number, so the aids can play them in sync.

![OpenASHA sends PC audio through the built-in radio on two synchronized L2CAP channels, one to each ear.](assets/asha-playback.svg)

The first prototype played *Mary Had a Little Lamb* in the left ear, then the right, then both together. Later, [we heard the melody through the native app](native/VALIDATION.md#physical-trial-on-12-december-2026). **The radio inside the handheld could do it all along.**

## Why your Bluetooth keyboard disconnects

Our workaround gives OpenASHA exclusive control of the built-in radio. It temporarily switches the adapter from the Windows Bluetooth driver to WinUSB, a USB driver included with Windows. That leaves Microsoft’s Bluetooth stack with no way to reach your keyboard, mouse or controller on that radio. Press **Stop** to restore the original driver.

![The keyboard and mouse stay connected when Windows controls the radio. They disconnect while OpenASHA uses that same radio.](assets/radio-ownership.svg)

A mouse with its own USB receiver can keep working because it uses a separate radio.

We tried sharing the radio through a virtual USB bridge. Our Bluetooth keyboard wouldn’t reconnect until we paired it again. We left the bridge out of the preview.

Could we write a driver to share it? A new kernel driver for a normal Windows 11 PC with Secure Boot enabled [needs Microsoft signing](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later-). We don’t have a signed driver for this. Signing would clear one hurdle. We still have to design and test a way to share the radio without breaking other connections or pairings.

[What we tried, what went wrong and how to test a fix →](docs/windows-audio.md)

## What Microsoft could fix

Microsoft could add ASHA playback to Windows so you could select your hearing aids in **Sound**. Even a public API for opening LE credit-based L2CAP channels would let us work on ASHA playback without taking the radio away from Windows.

We’d love to see the day you can pair your hearing aids, start a game, keep using your Bluetooth controller and never need to install OpenASHA.

## Try the preview

If both your PC and your hearing aids support LE Audio, [try Windows’ built-in support first](https://support.microsoft.com/en-us/accessibility/windows/using-hearing-devices-with-your-windows-11-pc).

> [!WARNING]
> **Unstable, unsigned preview for Windows 11 x64.** Only one MediaTek MT7922 Bluetooth adapter configuration is supported. Check for `USB\VID_0489&PID_E0F5&MI_00` in [Device Manager](docs/compatibility.md#check-your-computer). Scanning, pairing and listening disconnect other Bluetooth devices on that radio. Have a touchscreen, built-in controls or wired input ready.

You need a pair of **ASHA hearing aids**. We tested Oticon Real 1 on earlier builds. The current preview still needs listening tests. ASHA is playback only, so use a separate microphone for voice chat.

**[v0.2.7-preview.1](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.7-preview.1)** · [Install or upgrade](docs/setup.md) · [Previous preview](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.3-preview.1)

| Package | Best for | Integrity |
| --- | --- | --- |
| [Windows x64 MSI](https://github.com/rhematt/OpenASHA/releases/download/v0.2.7-preview.1/OpenASHA-Native-x64.msi) | Install for your account with a Start menu shortcut | [MSI SHA-256](https://github.com/rhematt/OpenASHA/releases/download/v0.2.7-preview.1/OpenASHA-Native-x64.msi.sha256) |
| [Portable ZIP](https://github.com/rhematt/OpenASHA/releases/download/v0.2.7-preview.1/OpenASHA-Native-x64.zip) | Run from a writable folder | [ZIP SHA-256](https://github.com/rhematt/OpenASHA/releases/download/v0.2.7-preview.1/OpenASHA-Native-x64.zip.sha256) |

[Verify the download](docs/setup.md#verify-the-download) before opening it. The app needs [Microsoft Edge WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). Installing the radio helper requires administrator approval.

### Your first listen

![OpenASHA playback controls with separate battery levels, volume, Release audio and Stop](docs/playback.png)

*OpenASHA with simulated readings. You can adjust volume, check both batteries and give another device a turn. Windows Sound still shows the speakers.*

1. Leave the built-in speakers selected in Windows. In OpenASHA, open **Help → Setup and recovery → Run checks**. Choose **Set up helper** if needed.
2. Choose **File → Add hearing aids**, or [copy saved pairs from 0.1.x](docs/setup.md#move-from-01x).
3. Pause other sources. Select **Connect** and play something familiar at low volume. Check both ears.
4. **Pause playback before pressing Stop.** Sound can return to the speakers.

## Help someone with the same hearing aids

If you try another pair, [tell us what you heard](https://github.com/rhematt/OpenASHA/issues/new?template=bug_report.yml). Did sound reach both ears? Did it stay there? Did your other Bluetooth devices reconnect after Stop? Include the hardware models and Windows build. Leave out names, device addresses and pairing records.

## Guides and support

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
