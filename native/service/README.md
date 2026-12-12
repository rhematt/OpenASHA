# Windows radio broker

OpenASHA needs temporary exclusive access to the supported MediaTek Bluetooth USB function. The C broker asks Windows to bind that one function to the inbox WinUSB driver and puts back its original OEM driver when the session ends. Other Bluetooth devices on this radio lose their connection during the session. No radio firmware, Secure Boot configuration or driver signing policy changes are involved.

## Build

Use an x64 Windows 11 development machine with Visual Studio C++ x64 tools, Windows SDK 10.0.28000.0 and the Visual Studio Installer's vswhere utility. From the repository root run the following command.

~~~powershell
.\native\service\build.cmd
~~~

The script compiles C17 with the static MSVC runtime. It writes two artifacts under `build\native`.

- `openasha_service.lib` links into the Rust app. Link it with advapi32, cfgmgr32, shell32, ole32, setupapi, newdev and uuid.
- `OpenASHA.Radio.exe` belongs next to the app. Windows starts this helper with elevation only for explicit setup, removal and recovery. The executable installed in Program Files runs on demand under the Service Control Manager.

Building does not register the service or touch the radio.

## Lease lifecycle

Use the C functions in [radio.h](radio.h) from a worker thread. Each returns zero on success or a Win32 error. The client operates one process-local lease.

1. `oa_radio_check()` verifies access to the installed service, an idle broker and the saved, running OEM driver. For a fresh installation, offer setup only if the service is absent (1060). The user may approve `oa_radio_setup()`. Existing installations of OpenASHA.Radio are reused without replacement.
2. `oa_radio_start()` requests ownership. A running service returns 170. If a competitor wins during startup, Windows may return 1056. The losing client never asks that service to stop. The call verifies that WinUSB is ready before returning success.
3. Send `oa_radio_heartbeat()` every three seconds on an independent thread for the full lease, including discovery, pairing, silence and reconnection. A failed heartbeat terminates the session. The client checks the broker process ID before sending controls to avoid signalling a replacement session.
4. Close the USB transport, stop and join the heartbeat thread, then call `oa_radio_stop()`. The call waits for Windows Bluetooth to return. If the worker exits unexpectedly, the broker begins restoration after 15 seconds without a heartbeat. Driver and PnP delays can extend recovery time.

The broker API uses the same service name, command 128 heartbeat and ordinary stop request as the previous release. No audio, hearing aid keys, executable paths or device selectors cross that API.

## Maintenance and recovery

Setup supports exactly one running USB\VID_0489&PID_E0F5&MI_00 function. It checks the staged OEM and inbox driver candidates first. It records the instance and published INF in the protected Program Files\OpenASHA Radio folder. Installation requires administrator approval under the same Windows account. The installing user receives only read and execute access to the files, and permission to query, start, stop and send the heartbeat to the service.

The broker refuses other hardware and unexpected driver nodes. The per-device interface registration is added only if absent or already equal to the OpenASHA registration. Restoration removes only the matching value. Missing heartbeats trigger restoration in the broker. An interrupted broker, failed PnP operation or power loss may still require manual recovery.

Stop both editions and wait for Windows Bluetooth before maintenance. If Windows Bluetooth remains unavailable, select **Restore Bluetooth** under **Help → Setup and recovery**. Recovery asks Windows for approval and refuses to interfere with a running broker. If Windows reports that a restart is required, the helper leaves that decision to the user.

The per-user MSI preserves the machine-wide service. `oa_radio_remove()` removes only an idle native installation with the expected service path and verified original Bluetooth driver. An earlier installation lacks the native ownership marker and must be managed with its own removal tool. If you have already removed 0.1.x, its original maintenance utility is in the [archived 0.1.3 package](https://github.com/rhematt/OpenASHA/releases/tag/v0.1.3). The two editions share this helper. Remove it only if neither edition needs it.

## Validation boundary

Building and isolated client checks do not validate a physical driver transition. Testing a new broker installation, watchdog recovery or actual ASHA playback requires a separate authorized hardware session with a non-Bluetooth way to control the PC.
