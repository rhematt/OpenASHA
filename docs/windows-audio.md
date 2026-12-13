# Why Windows can pair with a hearing aid and still be unable to play sound

[OpenASHA](../README.md) · [Compatibility](compatibility.md) · [Playback architecture](architecture.md)

Pairing lets two devices recognize and trust each other. To play sound, they also have to speak the same audio protocol.

On our Windows 11 test PC, both Oticon Real 1 aids answered requests for information. The PC could identify the left and right sides and read the audio port each aid wanted to use. That was enough to prove the aids were reachable. It was a long way from hearing anything.

## How phone streaming got a head start

| When | What changed | What it meant for people wearing hearing aids |
| --- | --- | --- |
| 2014 | [GN introduced ReSound LiNX for iPhone](https://www.gn.com/-/media/Files/Financial-Download-Center/2019/Annual-Report-2018/GN-Annual-Report-2018.pdf#page=6). | Compatible iPhones could stream directly to the aids without a separate device. |
| 2019 | [Google, GN Hearing and Cochlear rolled out ASHA on Android](https://www.gn.com/newsroom/news/2019/august/direct-streaming-to-people-with-hearing-loss). | Selected Android 10 phones gained direct playback over Bluetooth Low Energy. |
| 2022 | [The Bluetooth SIG completed LE Audio](https://www.bluetooth.com/press/completion-le-audio/), including [hearing access specifications](https://www.bluetooth.com/learn-about-bluetooth/feature-enhancements/le-audio/le-audio-specifications/). | Manufacturers had an industry standard for new devices. Existing aids still used the protocols their manufacturers had implemented. |
| 2023 | [Microsoft announced hearing aid support for Windows Insiders](https://blogs.windows.com/windows-insider/2023/10/18/announcing-windows-11-insider-preview-build-25977-canary-channel/). | The announced features required LE Audio support on both sides. |

An aid can support more than one of these systems. Look up the actual model. The words *Bluetooth Low Energy* on a specification sheet are insufficient to tell you which audio protocols it supports.

### Why did Microsoft choose LE Audio?

A common standard gives PC and hearing aid manufacturers a way to build interoperable products. [Windows’ LE Audio design](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-low-energy-audio) combines a Windows Bluetooth profile with audio drivers supplied by hardware vendors. [Microsoft’s compatibility guide](https://support.microsoft.com/en-us/accessibility/windows/using-hearing-devices-with-your-windows-11-pc) explicitly distinguishes ASHA and Made for iPhone (MFi) from LE Audio.

Those documents explain the design Microsoft shipped. We found no published explanation for omitting ASHA. Claims about licensing fees, rivalry or the expected return on that work would be speculation.

The protocols make different demands on the Bluetooth controller. LE Audio uses Bluetooth isochronous channels, designed to deliver data on a schedule. ASHA uses a different kind of channel over an ordinary Bluetooth Low Energy connection. Supporting both involves more than adding a codec.

## Where the Windows path stopped

The [ASHA specification](https://source.android.com/docs/core/connect/bluetooth/asha) calls for two kinds of communication with each hearing aid. The distinction explains why a device can answer Windows and still stay silent.

![Windows 11 could read both hearing aids’ details on the test PC, but offered no ASHA sound output.](../assets/windows-asha-gap.svg)

### Reading the audio port

Over the Generic Attribute Profile (GATT), the PC can read each aid’s side and its `LE_PSM_OUT` characteristic. The value is a Protocol/Service Multiplexer (PSM), much like a port number. It tells the PC which service to request when it opens a channel. Knowing the number doesn’t open the channel.

### Opening a channel to each ear

[Logical Link Control and Adaptation Protocol (L2CAP)](https://www.bluetooth.com/wp-content/uploads/Files/Specification/HTML/Core-61/out/en/host/logical-link-control-and-adaptation-protocol-specification.html) lets different kinds of traffic share a Bluetooth link. Even GATT reads use L2CAP underneath, through the [Attribute Protocol](https://www.bluetooth.com/wp-content/uploads/Files/Specification/HTML/Core-61/out/en/host/attribute-protocol--att-.html). ASHA audio needs an additional channel on each encrypted LE link.

1. **Connect.** The PC requests a credit-based L2CAP connection-oriented channel (CoC) at each aid’s PSM. Each ear grants its own initial credits.
2. **Start.** With the channels open and the links configured, the PC sends the ASHA Start command through GATT and waits for each aid to confirm it is ready.
3. **Stream.** Audio travels over the new channels. Each credit allows the sender to transmit one L2CAP data frame on that channel. When the PC uses its last credit for the left ear, it must wait for more from that aid. Credits for the right ear can’t be transferred. Matching sequence numbers let the aids identify audio from the same instant.

### What the Windows test established

Windows read both ports. The attempt to connect to the left aid’s reported PSM failed even while it still answered GATT requests. We could also request a shorter link interval while the Bluetooth keyboard kept working. Neither test opened an ASHA audio channel.

Microsoft documents [RFCOMM for Bluetooth sockets](https://learn.microsoft.com/en-us/windows/win32/bluetooth/bluetooth-and-socket) and [L2CAP connections for kernel profile drivers](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/creating-a-l2cap-client-connection-to-a-remote-device). We couldn’t find a supported interface to open ASHA’s **LE credit-based channels** through [Microsoft’s Bluetooth stack](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-driver-stack) on this PC. That’s a limit of the interfaces we tested. It doesn’t establish which features Windows uses internally.

## How OpenASHA gets sound to both ears

The [radio service](../native/service/README.md) temporarily binds the supported Bluetooth USB function to [WinUSB](https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/winusb-installation). This gives the app a way to talk to the controller directly. The app runs the Bluetooth host functions it needs in user mode.

![Audio from PC apps goes through OpenASHA to the built-in radio, which sends one synchronized stream to each hearing aid.](../assets/asha-playback.svg)

The [Rust audio and transport code](architecture.md#playback-path) captures Windows application audio, encodes each ear’s samples with G.722 and sends one frame per ear every 20 milliseconds. The [listening record](../native/VALIDATION.md#physical-trial-on-12-december-2026) distinguishes a test that reported streaming but produced silence from a later test where the listener actually heard sound in both ears.

The price is exclusive access. Windows normally manages the connections to your keyboard, mouse and controller. While WinUSB owns the Bluetooth function, those devices lose their host. A mouse using a separate USB receiver has a different path and can keep working.

![The keyboard and mouse stay connected when Windows controls the radio. They disconnect while OpenASHA uses that same radio.](../assets/radio-ownership.svg)

Selecting **Stop** closes the audio links and returns the radio to the original Windows driver. Pause media first, because sound can return to the speakers. If Bluetooth fails to return, follow the [recovery guide](troubleshooting.md).

### What happened when we tried sharing?

We tried letting Windows manage Bluetooth through a local virtual USB bridge. In that experiment a previously paired keyboard failed to reconnect and had to be paired again. We stopped using that approach. The bridge is excluded from the published preview.

We also tested the aids with the normal Windows driver in place. The keyboard kept working during discovery and timing checks. We never established simultaneous ASHA playback in that configuration.

## Would a signed driver solve it?

**Signing solves the loading problem. Sharing is a separate engineering problem.**

The preview uses the original Bluetooth driver and the WinUSB driver supplied with Windows. Its radio helper is a Windows service. The unsigned MSI and application are separate from kernel driver signing. Approving the helper as administrator grants permission to manage the adapter. It does not authorize new kernel code.

A new kernel driver for general use on Windows 11 with Secure Boot enabled needs [Microsoft signing](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later-). Microsoft offers [different signing routes for testing and distribution](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings). A private install does not by itself waive the requirement. OpenASHA leaves Secure Boot and driver signature enforcement in place.

Even with a signed driver, we would need a supported way to carry ASHA traffic alongside Windows traffic. Two independent Bluetooth hosts issuing commands to one radio could disagree about connection handles, encrypted links, available buffers or which host should process a disconnect. A signature does nothing to coordinate those decisions.

## What would count as a fix?

Microsoft could implement ASHA as a Windows playback profile, including a selectable sound output. Another useful step would be a documented interface for apps to open encrypted LE credit-based channels on connections Windows manages. That would address the shared radio problem. A normal Windows audio endpoint would still be a separate task for the project.

Here’s the test we want to pass on a single built-in radio.

- Start with a keyboard already paired in Windows. Leave its pairing and driver alone.
- Play a Windows video through both hearing aids while continuously typing on that keyboard.
- Stop, reconnect, sleep and resume. Confirm both ears stay in sync and the keyboard never needs pairing again.
- Repeat with a Bluetooth controller and check that volume, mute and recovery still work.

If you know of a documented interface that can do this, [open an issue](https://github.com/rhematt/OpenASHA/issues). The interface name, Windows build, controller model and a small reproducible result are more useful than a raw Bluetooth trace. Keep pairing keys, names and addresses private.
