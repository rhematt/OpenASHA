# Changelog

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
