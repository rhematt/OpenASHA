# Native ASHA transport

`asha_transport` is the Windows user-mode Bluetooth LE host for the native OpenASHA preview. Its public entry point is `Session`. The crate has no driver installation, service-control, microphone, clinical fitting or phone-control API.

**Hardware status**

The native preview reconnected both Oticon Real 1 aids through the MT7922 on a Windows 11 handheld using saved credentials. Both reported battery levels. The listener confirmed a four-second Windows melody in both aids. See the [validation record](../VALIDATION.md). New over-the-air pairing, real single-ear recovery and prolonged streaming still require physical validation.

## Ownership and lifetime

1. Call `Session::validate_pair` before interrupting other audio. This verifies the protected records in the selected user's store without opening a controller.
2. The calling worker obtains an exclusive lease from the radio helper and keeps its heartbeat running. Other Windows Bluetooth devices on that controller disconnect during the lease.
3. Call `Session::open` on the worker thread. It requires one registered OpenASHA WinUSB interface on USB VID 0489, PID E0F5, interface 00. The expected controller is an MT7922 with revision register 0x8A00. Only the known off state permits the temporary function-enable command. No firmware is installed.
4. Choose one operation per session. Use `scan` to list candidates, `enroll` to add a user-selected pair or `connect` to restore a pair. Enrollment and playback are separate.
5. Call `pump_until` every few milliseconds even while waiting for sound. Call `start` once before sending frames. `send` expects a wrapping sequence number and two 160-byte G.722 channel payloads every 20 ms. The audio engine owns encoding, gain ramp and timing. `attenuation` accepts signed ASHA volume steps only.
6. After silence, call `stop` and keep pumping for the next stream. On exit, drop the session before returning the lease. The worker must restore Windows Bluetooth on every path, including initialization failure.

## Bluetooth and audio behavior

- `usb.rs` handles WinUSB transfers. It keeps separate overlapped reads pending on the event and ACL input pipes. The read buffers and OVERLAPPED structures outlive cancellation and completion.
- `host.rs` serializes HCI commands, handles connection events, accounts for controller ACL buffers and reassembles L2CAP packets. Each link owns its own LE signaling and media credits.
- `att.rs` discovers ASHA, verifies the full HiSyncId, side and codec, reads the PSM and subscribes to AudioStatusPoint. A channel must offer MTU and MPS of at least 167 octets and at least eight initial credits. The encrypted link must sustain 20 ms timing and a transmit length of at least 167 octets. Audio starts only after Write Responses and successful AudioStatusPoint notifications from all active aids.
- `session.rs` coordinates the two ears. If one disappears, the caller can use `mono()` to downmix for the surviving aid. A low-duty scan waits for the missing saved identity. When it returns, playback pauses for resynchronization. A change in `revision()` requires fresh codec state and sequence zero. Loss of both links ends the session. A simultaneous disconnect does not identify the new audio source.
- Optional telemetry includes Battery Service, a read-only hearing-aid battery fallback, RSSI and selected Device Information values. The fallback does not implement Apple audio streaming.

## Pairing and privacy

The version 1 record format is compatible with the earlier OpenASHA app. `bond.rs` reads current-user DPAPI records, validates matching host identities and distinct peers, and handles both Secure Connections LTKs and existing legacy LTKs with EDIV/RAND. An authentication error never authorizes pairing, deleting a record or replacing keys.

New pairing requires explicit selection of a unique binaural ASHA advertisement group. `smp.rs` implements LE Secure Connections Just Works with a fresh P-256 key pair, 128-bit encryption and identity exchange. Just Works lacks authenticated user comparison. Pair only in a trusted environment with your own aids discoverable. Devices requiring passkeys, out-of-band exchange or legacy pairing cannot be newly enrolled by this implementation.

The advertised four-byte identifier is a discovery hint. The host checks the full eight-byte identifier and side over encrypted links before saving records. Each ear is saved separately with Windows DPAPI, so enrollment can resume after an interrupted right-side pairing. The code never requests peer-initiated rebonding, never derives Classic Bluetooth keys, and has no raw key export API.

## Development

Use the Rust MSVC x64 toolchain and Windows SDK. From the repository root, run `cargo check --locked --manifest-path native/transport/Cargo.toml`. This only checks the crate. Building the app also links WinUSB, Config Manager and Crypt32.

Private Windows checks used a scripted HCI controller and synthetic hearing aids. They covered discovery and cancellation, generated malformed event and ACL inputs, split ACL reassembly, Secure Connections confirmation, rejected identity and channel requests, DPAPI tamper detection, 5,000 stereo frame pairs, credit starvation and single-ear return. A separate interoperability check generated synthetic protected records with the earlier app and loaded them with the native validator. The scripted controller does not assess RF behavior, physical timing, device firmware, latency or hearing perception.

Relevant references include the [Android ASHA specification](https://source.android.com/docs/core/connect/bluetooth/asha), [Bluetooth Core Specification](https://www.bluetooth.com/specifications/specs/core-specification-6-0/) Vol. 3 Parts A, F, G and H and Vol. 4 Part E, [WinUSB functions](https://learn.microsoft.com/en-us/windows/win32/api/winusb/) and [Windows data protection](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata).
