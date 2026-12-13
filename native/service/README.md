# Windows radio broker

OpenASHA needs temporary exclusive access to the supported MediaTek Bluetooth USB function. The C broker asks Windows to bind that one function to the inbox WinUSB driver and puts back its original OEM driver when the session ends. Other Bluetooth devices on this radio lose their connection during the session. No radio firmware, Secure Boot configuration or driver signing policy changes are involved.

## Build

Use an x64 Windows 11 development machine with Visual Studio C++ x64 tools, Windows SDK 10.0.28000.0 and the Visual Studio Installer's vswhere utility. From the repository root run the following command.

~~~powershell
.\native\service\build.cmd
~~~

The script compiles C17 with the static MSVC runtime. It writes two artifacts under `build\native`.

- `openasha_service.lib` links into the Rust app. Link it with advapi32, cfgmgr32, shell32, ole32, setupapi, newdev and uuid.
- `OpenASHA.Radio.exe` belongs next to the app. Windows starts this helper with elevation only for explicit setup, updates, removal and recovery. The executable installed in Program Files runs on demand under the Service Control Manager.

Building does not register the service or touch the radio.

## Lease lifecycle

Use the C functions in [radio.h](radio.h) from a worker thread. Each returns zero on success or a Win32 error. The client operates one process-local lease.

1. `oa_radio_check()` verifies access to the installed service, an idle broker and the saved, running OEM driver. For a fresh installation, offer setup only if the service is absent (1060). The user may approve `oa_radio_setup()`. Explicit setup can update an older idle service. Normal connection never triggers elevation.
2. `oa_radio_start()` requests ownership. A running service returns 170. If a competitor wins during startup, Windows may return 1056. The losing client never asks that service to stop. The call verifies that WinUSB is ready before returning success.
3. Send `oa_radio_heartbeat()` every three seconds on an independent thread for the full lease, including discovery, pairing, silence and reconnection. A failed heartbeat terminates the session. The client checks the broker process ID before sending controls to avoid signalling a replacement session.
4. Close the USB transport, stop and join the heartbeat thread, then call `oa_radio_stop()`. The call waits for Windows Bluetooth to return. If the worker exits unexpectedly, the broker begins restoration after 15 seconds without a heartbeat. Driver and PnP delays can extend recovery time.

The broker API uses the same service name, command 128 heartbeat and ordinary stop request as the previous release. No audio, hearing aid keys, executable paths or device selectors cross that API.

## Restart recovery

The broker accepts `SERVICE_CONTROL_PRESHUTDOWN` and signals the normal stop event. The Windows default preshutdown timeout is unchanged. Startup, forced power loss and a stalled PnP service can still interrupt release. Before connecting, the app can request a single recovery after checking for a stopped service, the saved device, winusb.inf, WinUSB and the exact per-device OpenASHA registration. The elevated broker repeats the ownership checks. Its only optional SCM argument, `restore-owned`, selects a restore-only path. The client checks the service image for the matching capability before sending that argument. It never sends a stop or heartbeat during recovery.

To run just this check and recovery, start `OpenASHA.exe --recover-radio` as the normal user and wait for its exit code. Zero means the saved Windows adapter is running. No phone, audio or pairing work runs in this mode. The read-only setup check is unchanged.

Existing installations retain the same service registration, permissions and protected binding. Use **Help → Setup and recovery → Set up helper** for the one-time update. Alternatively, close the app and run the following PowerShell commands from the same account. The previous image remains in Program Files as `radio-service.previous`. For rollback, stop the app and run the same commands with `rollback` in place of `upgrade`. For a migrated 0.1.x service, roll back before using its original removal tool. Removing a native-owned service also removes its rollback copy. Helpers predating the v0.2.3 recovery update do not understand the recovery request.

~~~powershell
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$helper = Join-Path $env:LOCALAPPDATA 'Programs\OpenASHA Native\OpenASHA.Radio.exe'
$p = Start-Process -FilePath $helper -Verb RunAs -ArgumentList @('upgrade', $sid) -WindowStyle Hidden -Wait -PassThru
$p.ExitCode
~~~

## Maintenance and recovery

Setup supports exactly one running `USB\VID_0489&PID_E0F5&MI_00` function. It checks the staged OEM and inbox driver candidates first. It records the instance and published INF in the protected Program Files\OpenASHA Radio folder. Installation requires administrator approval under the same Windows account. The installing user receives only read and execute access to the files, and permission to query, start, stop and send the heartbeat to the service.

The broker refuses other hardware and unexpected driver nodes. The per-device interface registration is added only if absent or already equal to the OpenASHA registration. Restoration removes only the matching value. Missing heartbeats trigger restoration in the broker. An interrupted broker, failed PnP operation or power loss may still require manual recovery.

Stop both editions and wait for Windows Bluetooth before maintenance. If Windows Bluetooth remains unavailable, select **Restore Bluetooth** under **Help → Setup and recovery**. Recovery asks Windows for approval and refuses to interfere with a running broker. If Windows reports that a restart is required, the helper leaves that decision to the user.

The per-user MSI preserves the machine-wide service. `oa_radio_remove()` removes only an idle native installation with the expected service path and verified original Bluetooth driver. An earlier installation lacks the native ownership marker and must be managed with its own removal tool. If you have already removed 0.1.x, its original maintenance utility is in the [archived 0.1.3 package](https://github.com/rhematt/OpenASHA/releases/tag/v0.1.3). The two editions share this helper. Remove it only if neither edition needs it.

## Validation boundary

Building and isolated client checks do not validate a physical driver transition. Testing a new broker installation, watchdog recovery or actual ASHA playback requires a separate authorized hardware session with a non-Bluetooth way to control the PC.
