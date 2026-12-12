# Architecture

OpenASHA implements an ASHA source on Windows. The desktop application assigns names to local saved sets and starts the stream worker. The worker reads the Windows audio mix and exchanges Bluetooth traffic with the aids. A small service binds the radio to the appropriate installed Windows driver.

## Components

| Component | Role |
| --- | --- |
| WPF dashboard | Presents saved sets, pairing, Connect and Stop. Displays and adjusts stream level and shows supported battery readings. |
| Native C++ audio helpers | Capture stereo application audio through WASAPI process loopback, check the speaker endpoint and manage its mute state during a session. |
| Python worker | Maintains the per-user profile and Bluetooth state, discovers the aids and streams audio using Google Bumble. PyAV provides resampling and G.722 coding. |
| Windows radio service | Owns the driver transition for the supported USB function and its watchdog. Starts on demand and restores the original driver when the worker releases it or the heartbeat stops. |

OpenASHA uses application loopback to capture the Windows mix and suppresses audible duplication by muting the default built-in speakers during an active session. The app keeps capture, encoding and Bluetooth payloads in memory. The driver service has no audio path or access to the saved keys. [Microsoft application loopback sample](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/).

## ASHA stream

1. Discover the expected left and right devices and establish encrypted LE links. During enrollment, use the ASHA service advertisement to group candidates. Verify the full set identifier and side on each link before saving.
2. Read the ASHA properties and each aid's audio PSM. Open an LE L2CAP credit-based channel to each aid and validate G.722 support, link timing, packet limits and credits.
3. Convert the Windows mix to 16 kHz. Encode the left and right channels separately. At the verified 20 ms interval, each side gets a sequence byte followed by 160 bytes of G.722 per frame.
4. Honor ASHA flow control and ask both aids to acknowledge Start before streaming. Keep the capture queue short to bound latency. After sustained silence, send Stop and keep a connected set ready to resume audio.
5. Close both streams and return control of the radio to the Windows Bluetooth driver. ASHA is a playback transport. [Android ASHA specification](https://source.android.com/docs/core/connect/bluetooth/asha).

One audio link can recover independently. During recovery the surviving side can play a mono mix while the worker tries the saved identity of the other side. Validate real hardware reports separately from simulated behavior. Battery readings are separate from audio transport and depend on the available characteristics.

## Radio ownership and recovery

The documented Windows Bluetooth APIs used here do not provide the ASHA LE credit-based channel path this app needs. OpenASHA temporarily binds one verified USB Bluetooth function to Microsoft's inbox WinUSB driver and then runs a user-mode Bluetooth host. Other Windows Bluetooth devices using that controller must wait for the original binding to return. The installer chooses the target based on its supported hardware ID and preserves a reference to the existing OEM driver for restoration.

The `OpenASHA.Radio` service changes the binding through Windows device-install APIs. Installation requires explicit UAC approval. It records the verified device instance and OEM INF under `Program Files\OpenASHA Radio`. The worker talks to the helper using fixed Windows service controls. A missing heartbeat for 15 seconds triggers restoration. A manual [restore procedure](troubleshooting.md#bluetooth-did-not-return-after-stop) covers failures outside that normal lifecycle. [Microsoft WinUSB documentation](https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/winusb-installation) · [Google Bumble](https://github.com/google/bumble) · [PyAV](https://pyav.org/docs/stable/).

## Data on disk

Set metadata, protected bond records and listener logs live in `build\exclusive` in the running app folder. User-entered names are local metadata. OpenASHA uses the full verified ASHA identity and per-ear keys to reconnect and does not use the display name as a device identifier. Pairing records use the current-user Windows Data Protection API. Removing a set deletes its records from this profile store. Shared driver package files and Windows pairing records are separate. [CryptProtectData](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata).
