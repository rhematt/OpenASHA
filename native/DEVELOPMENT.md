# Developing OpenASHA Native

The application runs as a standard user on Windows 11 x64. A small service brokers a temporary driver transition for one verified USB Bluetooth function. The client supports the existing installation of this service. No test signing or kernel driver project is required.

## Build

Use an x64 Developer Command Prompt or PowerShell with Git, Visual Studio C++ x64 build tools, Windows SDK 10.0.28000.0, PowerShell 7 (`pwsh.exe`) and the stable Rust MSVC x64 toolchain on PATH. The reference build used Rust 1.100.1. The initial Cargo build needs crates.io access. Keep the lockfiles in source control.

From the repository root run

~~~powershell
.\native\build.cmd
~~~

The script selects Visual Studio with vswhere, builds the C service and static client library, sets up the Rust release profile, links the resource script, collects license notices and calls the C installer authoring tool. The resulting files are under `build\native`.

| Output | Purpose |
| --- | --- |
| `package\OpenASHA.exe` | Native dashboard, tray, audio worker and child speaker guard |
| `package\OpenASHA.Radio.exe` | Privileged helper installation, recovery and service |
| `OpenASHA-Native-x64.msi` | Per-user installer with a separate preview identity |
| `OpenASHA-Native-x64.zip` | Portable distribution with the same executables and notices |
| `*.sha256` | File integrity checksums |

Keep the package staging directory clean. Copy the five package files to a different folder before running a build. Running the app inside the staging directory can put personal records there. The packaging script rejects extra files and folders. It remaps local source paths before compiling. Package codes and archive timestamps vary between builds.

## Application structure

- [app/src/main.rs](app/src/main.rs) owns the view, current action, profile selection and one-shot startup. It reads events on the Windows UI thread. Closing and stopping wait for radio cleanup.
- [app/src/ui.rs](app/src/ui.rs) defines screen layout, navigation, spacing, type hierarchy and action labels. [app/shell.c](app/shell.c) owns Win32 windows, native controls, UI Automation roles, focus, DPI, colour selection, notification and input.
- [app/src/store.rs](app/src/store.rs) keeps the format of the existing protected pair records. Import uses fresh destinations and never copies an old phone authorization or enables sign-in.
- [app/src/worker.rs](app/src/worker.rs) coordinates setup, radio ownership, restoration, the 20 ms audio loop, single-ear recovery and idle behaviour. A heartbeat runs independently of transport waits.
- [app/src/phone.rs](app/src/phone.rs) uses Windows media sessions and Apple Media Service for playback priority. The approved device is saved with user-scoped DPAPI. Windows Bluetooth must be active for a phone command.
- [Transport](transport/README.md), [audio](audio/README.md), [service](service/README.md) and [installer](installer/README.md) describe the individual native components and their limits.

## Interaction conventions

Keep Ctrl+1, Ctrl+2 and Ctrl+3 mapped to Playback, Hearing aids and Settings. The menu bar is the primary navigation surface. Use one primary action for the current step. Display state in words and colour. Keep [menu resources](app/app.rc), [command identifiers](app/commands.h), Rust actions and the [Explorer integration](app/desktop.h) in sync. A missing battery is unknown and should never read 0%. Maintain a minimum 40-unit target for primary buttons. Retain keyboard access to the same controls as touch. Keep destructive actions separate from selection and ask for confirmation with the chosen name. Only explicit user actions can start enrollment, delete protected records, enable phone control or install a service.

## Verification

1. Use a new output folder without a profile. Confirm neither launch nor Add hearing aids touches Bluetooth. Check empty and incomplete profiles, single-instance activation and setup launch. Repeated window activation must not trigger playback.
2. Verify dark, light and high contrast using an appropriate test account. Inspect display scaling, Tab order, Back, Escape, text entry, tray activation and gamepad actions. Exercise sign-in options in a disposable account.
3. Run **Help → Setup and recovery → Run checks**. Stop there unless a hardware test is authorized. Keep a wired or built-in control available and pause private audio.
4. With authorization, use a saved set and connect. Inspect each side’s battery and RSSI. After starting low-level media, check **View → Device details**. Compare sent frames, frames carrying audio, credit misses, input and output sample peaks, timing and discontinuities. Values describe the latest link in this app session. Submission to the USB controller cannot prove acoustic output. Get separate confirmation from the listener.
5. Pause the media and wait for ASHA Stop after eight seconds of silence. Resume and check both channels. Use Stop and confirm the original driver and previous speaker mute state. Test reconnection, phone arbitration, long playback and interrupted-session recovery separately.
6. Run the [MSI preflight](installer/README.md#release-checks). Inspect the MSI database, embedded cabinet and ZIP allowlist. Compare checksums with the staged files. Test installation, maintenance and removal on a separate Windows machine before promoting a preview.

Report unexpected behaviour without keys, pairing files, device identifiers, private media or raw Bluetooth traces. Follow the project [security policy](../SECURITY.md).
