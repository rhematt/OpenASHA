# Changelog

## [0.2.7 preview 1](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.7-preview.1) · 13 December 2026

**Unstable prerelease.** Please test upgrades, listening in both ears, switching sources and restoring Bluetooth. The [previous public preview](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.3-preview.1) used the original native controls.

- Rebuilt the dashboard with Microsoft Fluent UI React in WebView2. The Windows menus, tray and radio helper remain native.
- Added **Audio sources**. Direct playback works without a phone pairing and waits for Windows audio by default on automatic startup. **Release audio** returns the radio to Windows while keeping the listener ready.
- Added controls for switching on sustained game and app audio. The listener can pause a single Windows player while releasing the hearing aids.
- Made remote Pause optional for one selected device. Apple Media Service is supported. Generic Media Control Service is experimental and awaits hardware testing.
- Added release timing to **Device details** and guidance for a busy pair. See the [validation record](native/VALIDATION.md) for the limits of the earlier hardware trials.

## [0.2.3 preview 1](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.3-preview.1) · 13 December 2026

- Fixed overlapping battery and volume labels when the window opens maximized or changes size.
- Added dashboard access to iPhone priority, a connection check and a retry action. Startup now opens the saved Apple Media Service directly.
- Added an optional Xbox mode sign-in task for Windows handhelds.
- Improved audio scheduling and speaker mute checks during playback.
- Added early shutdown restoration and recovery of interrupted Bluetooth sessions. After upgrading, use **Help → Setup and recovery → Set up helper** once.

## [0.2.2 preview 1](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.2-preview.1) · 12 December 2026

- Fixed an MSI failure during AppSearch. Windows Installer now finds the table required for the Windows build check. The package generator verifies that the lookup columns are queryable before publishing an MSI.
- Made Rust and C the primary implementation. Removed the old runtime, build scripts and obsolete screenshot from the current source. The [0.1.3 tag](https://github.com/rhematt/OpenASHA/tree/v0.1.3) retains that implementation.
- Updated the [migration and Xbox mode instructions](docs/setup.md). Confirmed a per-user MSI installation, migration of an existing profile and the saved Windows **Start at log in** choice on a handheld. A fresh sign-in and live playback on this build still need testing.

## [0.2.1 preview 1](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.1-preview.1) · 12 December 2026

- Introduced the Windows menu bar, keyboard commands, resizable dashboard, theme-aware menus, tray controls and taskbar actions.
- The original MSI can fail with error 2228 during AppSearch. Use the newer installer.

## [0.2.0 preview 1](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.0-preview.1) · 12 December 2026

- Introduced the Rust and C application, audio engine, Bluetooth LE host and service with a dedicated per-user installation.
- Confirmed a short melody in both ears with a previously paired set. See [hardware validation](native/VALIDATION.md).

## Legacy editions

The following entries describe the retired Python and C# application. Its [final release](https://github.com/rhematt/OpenASHA/releases/tag/v0.1.3) is retained for rollback.

## 0.1.3

- Choose **Connect on startup** for a saved pair in Settings. OpenASHA can now connect at sign-in in Xbox mode, with the dashboard visible or in the tray.
- Keep **Wait for Windows audio** enabled to defer the Bluetooth switch until playback starts.
- Allow Windows audio and Bluetooth time to become available at sign-in. Startup never starts a pairing scan.

## 0.1.2

- Choose dashboard, tray or manual startup from the new Settings page. The installer now defaults to opening the dashboard at sign-in.
- Keep the minimized dashboard in Xbox Task View. Configure what happens when the window closes.
- Remember **Wait for audio** across sessions. Manage iPhone priority and restore Windows Bluetooth from Settings.
- Retry Windows audio initialization when the dashboard is activated or Connect is pressed.

## 0.1.1

First public Windows x64 preview.

- Install, repair or remove OpenASHA through a native Windows Installer wizard.
- Choose tray startup at sign-in and finish playback setup in the app.
- Click the colour-coded tray icon to see battery readings and audio levels, adjust volume or release the aids to a phone.
- Restore the window after hidden startup and minimize it repeatedly without leaving an extra taskbar window.

## 0.1.0

Initial local Windows x64 preview.

- Stream Windows audio to a binaural ASHA set through a supported MediaTek Bluetooth controller.
- Find a new set, enter a local name and save its protected pairing records.
- Choose, rename or remove saved sets from the **Hearing aids** screen.
- Install with a per-user MSI or extract a portable ZIP. Run in the notification area at sign-in and close the dashboard without interrupting playback.
- Adjust volume and mute. See battery levels when the aids report supported battery data.
- Temporarily release the radio to Windows and resume playback when the aids are available.
- Install or remove the demand-start radio helper with explicit administrator approval.

The preview uses one Bluetooth radio at a time for OpenASHA streaming. It restores the installed Bluetooth driver when the session ends. See [compatibility](docs/compatibility.md) and [installation and recovery](docs/setup.md).
