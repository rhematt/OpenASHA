# Install and upgrade OpenASHA Native

[Compatibility](compatibility.md) · [Playback controls](../native/README.md) · [Recovery](troubleshooting.md)

The [v0.2.3-preview.1 setup guide](https://github.com/rhematt/OpenASHA/blob/v0.2.3-preview.1/docs/setup.md) covers the previous release. This unstable preview adds **Audio sources** and a Fluent dashboard. It requires the [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).

## Choose a package

Download the [unstable preview](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.7-preview.1) or [build this checkout](build.md). The MSI and ZIP for a given version contain the same five application files. Each folder has its own settings and protected records.

- **MSI** provides a per-user wizard, a Start menu entry named **OpenASHA Native**, repair and uninstall. Its default location is `%LOCALAPPDATA%\Programs\OpenASHA Native`.
- **ZIP** is portable. Extract it into a writable folder and keep all five files together. Moving the folder can break sign-in. Turn off startup before moving and set it again afterward.

## Verify the download

Download the matching `.sha256` file into the same directory. From that directory run the following in PowerShell, substituting the ZIP filename if needed.

~~~powershell
$file = 'OpenASHA-Native-x64.msi'
$expected = ((Get-Content -LiteralPath "$file.sha256" -Raw).Trim() -split '\s+')[0]
if ($expected -notmatch '^[0-9a-fA-F]{64}$' -or (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected) {
    throw 'Checksum mismatch. Do not run this file.'
}
~~~

The preview is unsigned. A checksum checks file integrity against the published value. It does not establish the publisher's identity. Keep Windows security settings enabled.

## First installation

1. Keep a non-Bluetooth way to control the computer. The radio becomes unavailable to other Bluetooth devices while listening.
2. Install the MSI or extract the ZIP. Open **OpenASHA Native** as your regular Windows user.
3. Select **Help → Setup and recovery → Run checks**. This checks the service and audio output without switching drivers. If needed, choose **Set up helper** to install the demand-start radio service. Approve it under the same Windows account. The MSI itself does not install this service.
4. For a new pair, use **File → Add hearing aids**. Put only the intended aids in pairing mode. Check the pair and name before confirming. Scanning temporarily interrupts other Bluetooth devices. New enrollment still needs independent hardware validation.
5. Keep the built-in speakers as your default Windows output. Pause other audio. Select **Connect**, then play familiar sound at low volume. Verify both sides. Pause the source before pressing **Stop**.

## Move from 0.1.x

The MSI uses a different product identity and can coexist with the original during migration. Both editions can use the same radio service. Avoid running both listeners together.

1. Record the old startup, close, minimize, playback trigger and phone preferences. In the old app, disable startup, stop playback, wait for Bluetooth to return and exit through the tray.
2. Install OpenASHA Native under the same Windows account. Leave the original installed until you have verified the migration.
3. Select **File → Copy saved pairs**. The importer reads the installed 0.1.x profile. It copies complete left and right sets into the current app folder and skips existing matches. Check the set name and select the intended pair under **View → Hearing aids**.
4. Recreate startup and window choices under **Settings → Open settings**. Import leaves sign-in, automatic connection and media control off on a fresh profile. If you want to pause a remote player, enable it under **Settings → Audio sources** in 0.2.7 or **Settings → iPhone priority** in v0.2.3. Direct playback needs no remote.
5. Check the new app, including a short listening session when convenient. Exit it. In Windows **Settings → Apps → Installed apps**, remove **OpenASHA** (0.1.x). Keep **OpenASHA Native** and the shared **OpenASHA.Radio** service. Uninstalling the old app may leave its private `build\exclusive` folder and Python environment. Verify the new copy before deleting old personal data.

For a rollback, stop and exit Native, disable its startup and use the [0.1.3 release](https://github.com/rhematt/OpenASHA/releases/tag/v0.1.3) with its own instructions. Keep a private backup of the original profile on the same Windows account.

## Xbox mode startup

This applies to Windows 11 gaming handhelds. It does not install software on an Xbox console.

1. Select the pair under **View → Hearing aids**. Open **Settings → Open settings**.
2. Under **At sign-in**, choose **Dashboard**. Leave **Minimize to tray** unchecked to find the window in Task View. Choose **Tray only** if a visible dashboard is unnecessary.
3. Enable **Connect on startup** for the selected pair. **Wait for Windows audio** defers the radio switch. In 0.2.7, direct mode also enables **Wait for playback at startup** by default under **Audio sources**. For immediate direct connection, clear both settings.
4. Open **Settings → Windows startup apps**. In Windows **Apps → Startup**, set **OpenASHA Native** to **Start at log in** when Xbox mode offers that choice. A normal desktop startup shortcut alone may defer launch until the desktop opens. See [Microsoft's Xbox mode startup guidance](https://support.microsoft.com/en-us/servicing/os/windows/docs/2025/10/windows-gaming-full-screen-experience).
5. If the shortcut waits for the desktop, enable **Xbox mode sign-in task** in OpenASHA. It starts the same app eight seconds after sign-in under your account, including on battery power. Selecting **Off** removes the task and shortcut.
6. At the next normal sign-in, open Task View before switching to the desktop. Check for one dashboard and the expected connection state. Verify audio with familiar content. If the application starts twice, check both editions and any portable copies.

In 0.2.7, a new Play request from a Windows media player can start listening. Enable **Switch for game and app audio** to respond to sustained app sound as well. Short system sounds are filtered. In v0.2.3, alerts can trigger listening.

**Stop** ends the current session. Launching again can reconnect automatically. For a session without automatic connection, exit the running app and start the installed executable with `--setup`.

## Update or remove

After upgrading to 0.2.7, verify **Settings → Audio sources**. A saved remote record alone never enables Pause. Check the selected device before allowing remote control.

Exit through **File → Exit OpenASHA** before an update. Install the newer native MSI over the existing native edition. For ZIP updates, replace the five distributed files while preserving the private `build\exclusive` folder. Keep the app and bundled helper from the same package. After upgrading, choose **Help → Setup and recovery → Set up helper**. This updates an idle helper that lacks restart recovery after administrator approval. If Windows Bluetooth is unavailable, choose **Restore Bluetooth** first. See [rollback](../native/service/README.md#restart-recovery).

For removal, set **At sign-in → Off**, stop playback and wait for Bluetooth to return. Remove a native-owned helper through **Help → Setup and recovery** only if no other edition uses it. Then exit and uninstall the MSI through Installed apps. Portable users can remove their folder after backing up any needed records. See [radio service ownership](../native/service/README.md#maintenance-and-recovery).
