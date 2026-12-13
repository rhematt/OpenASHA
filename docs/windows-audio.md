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

The [Android Open Source Project’s ASHA specification](https://source.android.com/docs/core/connect/bluetooth/asha) describes two separate jobs.

1. **Set up the stream.** Read the hearing aid properties and audio port, negotiate playback and receive status updates through the Generic Attribute Profile (GATT).
2. **Send the sound.** Open an encrypted Bluetooth LE L2CAP connection-oriented channel for each ear. The aid grants credits that tell the sender how much data it can accept. The two ears have separate credit counts but need matching audio sequence numbers.

In Windows we read both ports over GATT. A connection attempt to the reported port failed even while the aid still answered GATT requests. Requesting a shorter connection interval also left the keyboard working, but that test established only that Windows could adjust the link timing.

Microsoft documents [RFCOMM for Bluetooth sockets](https://learn.microsoft.com/en-us/windows/win32/bluetooth/bluetooth-and-socket) and [L2CAP connections for kernel profile drivers](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/creating-a-l2cap-client-connection-to-a-remote-device). The presence of L2CAP in the [Windows Bluetooth stack](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-driver-stack) does not establish that an application can open the particular LE credit-based channels ASHA needs. We have yet to find a supported interface that lets OpenASHA do that on the tested PC while Windows retains the adapter. That finding is limited to the interfaces and hardware we tested.

## How OpenASHA gets sound to both ears

The [radio service](../native/service/README.md) temporarily binds the supported Bluetooth USB function to [WinUSB](https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/winusb-installation). This gives the app a way to talk to the controller directly. The app runs the Bluetooth host functions it needs in user mode.

The [Rust audio and transport code](architecture.md#playback-path) captures Windows application audio, encodes each ear’s samples with G.722 and sends one frame per ear every 20 milliseconds. The [listening record](../native/VALIDATION.md#physical-trial-on-12-december-2026) distinguishes a test that reported streaming but produced silence from a later test where the listener actually heard sound in both ears.

The price is exclusive access. Windows normally manages the connections to your keyboard, mouse and controller. While WinUSB owns the Bluetooth function, those devices lose their host. A mouse using a separate USB receiver has a different path and can keep working.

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
