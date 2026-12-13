# How OpenASHA plays Windows audio

OpenASHA streams application audio to two ASHA hearing aids. The Rust application runs as the signed-in user. A C service switches one supported USB Bluetooth function between the original Windows driver and WinUSB. The application implements the Bluetooth LE host while it owns that radio. Other Bluetooth devices using it disconnect.

For the background on ASHA, Windows driver signing and the keyboard tests, see [Why pairing can leave you without sound](windows-audio.md).

## Playback path

| Stage | Responsibility |
| --- | --- |
| [Capture](../native/audio/README.md) | Windows process loopback captures the mix outside the OpenASHA process tree. The audio engine checks the default speaker route and mutes the speakers. A guard process helps restore their previous mute state after an unexpected exit. |
| [Radio access](../native/service/README.md) | The service checks the adapter and original driver before switching to WinUSB. A separate heartbeat lets it detect a lost client. |
| [Link setup](../native/transport/README.md) | The host reconnects two encrypted links, checks the pair identifier and side, reads each aid's audio port over GATT and opens a separate LE L2CAP credit-based channel for each ear. |
| [Streaming](../native/app/src/worker.rs) | Each 20 ms block contains 320 samples per ear at 16 kHz. The worker sends a shared sequence number and 160 bytes of G.722 per ear. Each channel has its own credits. |
| [Recovery](troubleshooting.md) | Stop closes the links and returns the USB function to its original driver. The audio guard restores the previous speaker mute state. |

The [ASHA specification](https://source.android.com/docs/core/connect/bluetooth/asha) describes the control point and media path. Discovering the service establishes neither audio channel. OpenASHA waits for a write response and a successful AudioStatusPoint notification from each active aid before sending frames. The sent counters measure host submissions. The [validation record](../native/VALIDATION.md) separates those observations from listening trials.

## Audio sources

The 0.2.7 preview separates three decisions in [the switching policy](../native/app/src/handoff.rs).

1. **When to request playback.** Direct mode can start on Connect or wait for Windows playback. Automatic startup in direct mode waits by default. A Windows media session entering Play can trigger a request. The optional game and app path also checks for sustained audio outside system sounds. After a release it requires a quiet interval first.
2. **Whether to ask a remote to pause.** Direct mode goes straight to the aids. With one explicitly selected remote enabled, OpenASHA uses Windows Bluetooth before taking the radio. Sign-in alone yields to active remote playback. A subsequent user request can send Pause. A successful write still requires confirmation of the paused state.
3. **When to give the radio back.** If both links disappear, the worker releases the adapter and can pause a single active Windows player while closing the links. A new Windows Play request or **Resume on PC** can reconnect. A link loss cannot identify which device, if any, took over.

A phone already using the aids may leave no ASHA channel available. In a [direct trial](../native/VALIDATION.md), one aid returned `0x0004` before the ASHA Start command. Pausing that phone allowed Windows playback. Other causes are possible. See [busy aids](troubleshooting.md#aids-busy) for recovery.

| Session state | Radio owner | Built-in speakers |
| --- | --- | --- |
| Waiting for Windows audio or released | Windows | Muted by OpenASHA |
| Connected, including silence or app mute | OpenASHA | Muted by OpenASHA |
| Stopped after successful restoration | Windows | Previous mute state |

An ASHA Stop during silence leaves the links available for another stream. **Release audio** closes the links but keeps the listener running. **Stop** ends the listener.

## Optional remote control

The [remote module](../native/app/src/phone.rs) supports [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html). An experimental [Generic Media Control Service client](../native/app/src/gmcs.rs) checks for Pause support, watches the control point result and reads the final media state. See the [Bluetooth SIG Media Control Service specification](https://www.bluetooth.com/wp-content/uploads/Files/Specification/HTML/35697-MCS-html5/out/en/index-en.html). GMCS needs hardware validation.

Both paths require a separate Windows pairing and service access. Neither can control calls or guarantee that a player will give up the audio route. Battery telemetry from the aids is independent of media control. OpenASHA does not implement MFi audio handoff.

## Desktop and service boundaries

- The Fluent dashboard uses Microsoft Fluent UI React in WebView2. The app bundles its interface locally. Windows menus, the tray and taskbar commands remain native.
- Rust owns the selected profile, protected pairing records and worker. The dashboard receives display state and sends control requests. Pairing secrets, arbitrary file operations and privileged service commands must stay outside the web content.
- The [MSI](../native/installer/README.md) installs the application for the current user. Administrator approval for the radio service is separate. The service has no use for pairing secrets, captured audio or media titles.
- The [startup settings](setup.md#xbox-mode-startup) control whether the dashboard appears at sign-in and which pair may connect. On a fresh launch, `--setup` skips automatic connection. A second launch activates the existing window.

See the [security policy](../SECURITY.md) and [development guide](../native/DEVELOPMENT.md) before modifying these boundaries.
