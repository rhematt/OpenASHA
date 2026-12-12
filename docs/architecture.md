# How OpenASHA plays Windows audio

The current release is a Rust and C application for Windows 11 x64. It uses a Windows service for the driver transition and a user-mode Bluetooth host for streaming. It does not install a custom kernel driver or create a Windows sound endpoint.

## One listening session

1. **Start and select.** The [app](../native/app/src/main.rs) loads the selected local pair and settings. A second launch activates the first window. Only a saved set selected for automatic connection starts listening at launch. The `--setup` argument suppresses that start on a fresh launch.
2. **Capture.** The [audio component](../native/audio/README.md) uses Windows process loopback, excluding the app's own process tree. It checks the speaker route and guards speaker mute. A separate process helps restore the previous mute state after an unexpected exit. Start and stop on a quiet source.
3. **Acquire the adapter.** The [broker](../native/service/README.md) checks the supported USB function and saved OEM binding. For a lease it switches that function to WinUSB. Windows cannot use the same radio concurrently. A separate heartbeat lets the broker detect a lost client.
4. **Open both links.** The [transport](../native/transport/README.md) communicates directly with the controller, reconnects the two encrypted links and validates ASHA properties and side. It opens a separate LE L2CAP credit-based audio channel using each aid's reported port. Reading a GATT characteristic does not establish either audio channel.
5. **Stream.** The [worker](../native/app/src/worker.rs) coordinates the two ears. Each 20 ms block produces 320 samples per ear at 16 kHz. Each packet contains a shared sequence number and 160 G.722 bytes for that ear. The two channels have independent credits. Device details report frame submissions and capture statistics. Listener confirmation is needed to establish audible playback.
6. **Release.** A stream can stop during silence while the listener remains connected. The dashboard's **Stop** ends the session, closes the transport and requests restoration of the OEM driver. The guard restores the previous speaker state. Wait for Windows Bluetooth to return.

## Phone and startup

The optional [phone integration](../native/app/src/phone.rs) uses Apple Media Service to request Pause before acquiring the radio. It can observe supported Windows media sessions for a return request. It does not implement the MFi audio protocol or guarantee call priority. Connection setup and driver changes take time.

The per-user Startup shortcut controls launch. The app's preference selects which saved pair may connect. Windows controls whether activation happens in Xbox mode or is deferred until desktop entry. See [startup](setup.md#xbox-mode-startup).

## System boundaries

- The signed Windows driver stack is restored between leases. No stack-sharing path is shipped.
- The service owns the radio transition. The UI owns the profile and protected keys. The app does not send captured audio, pairing secrets or media names to the service.
- The [MSI](../native/installer/README.md) installs files and a shortcut. Service installation is separate. See the [security policy](../SECURITY.md) before reporting an issue.
- The Windows and hardware checks in the [validation record](../native/VALIDATION.md) describe what has been exercised. They do not establish compatibility with arbitrary radios or hearing aids.
