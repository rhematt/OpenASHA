# OpenASHA Native 0.2.7 preview 1

OpenASHA streams Windows application audio to a pair of ASHA hearing aids. You can listen without pairing a phone to your PC. For voice chat, choose a separate microphone in Windows Sound.

## Before connecting

- Use Windows 11 x64 and the Microsoft Edge WebView2 Evergreen Runtime. The dashboard loads from the app.
- Check for a MediaTek MT7922 Bluetooth adapter with hardware ID `USB\VID_0489&PID_E0F5&MI_00`. Both the original driver and the Windows WinUSB driver must be available.
- Use a matching left and right pair with encrypted ASHA connections, 20 ms timing and G.722 at 16 kHz. Previous builds played sound on Oticon Real 1 aids. Other models need testing.
- Select the built-in speakers as the default Windows output. OpenASHA uses application audio capture. Protected or exclusive audio may be silent.

**Keep a touchscreen, built-in controls or wired input available.** Scanning, pairing and listening disconnect other Bluetooth devices on this adapter. Pause private media before stopping or exiting. Sound can return to your speakers.

## Install or update

1. Verify the SHA-256 checksum of your MSI or ZIP. The MSI installs for your Windows account. Extract a ZIP to a writable folder and keep its five files together.
2. To update, close the existing copy through **File → Exit OpenASHA**. Keep the same installation folder and preserve `build\exclusive`. For a move from 0.1.x, use **File → Copy saved pairs** before removing the older app. Configure sign-in and remote control separately.
3. Open **Help → Setup and recovery → Run checks**. Select **Set up helper** on a new installation or when an older helper needs updating. Approve the Windows administrator prompt under the same account. The MSI leaves the system service in place.
4. Choose **File → Add hearing aids** if you need a new set. Put only the intended aids in pairing mode. Choose **Scan**, select the correct set under **Available pairs**, enter a **Pair name** and choose **Pair**. You can select, rename and remove sets under **View → Hearing aids**. Removing a set deletes its local records and may require pairing again.

## First listen

Pause any phone or tablet already playing through the aids. Choose **Connect**, then play a familiar track at low volume. Playback starts at 30% or less. Use the slider or volume buttons to adjust it. The two battery readings come from the aids. A dash means the level is unavailable.

| Action | Result |
| --- | --- |
| **Mute** | Silence the hearing aids while keeping the connection. |
| **Release audio** | Give the radio back to Windows and keep listening for a new playback request. The speakers stay muted. |
| **Resume on PC** | Ask the aids to accept Windows audio again. Pause other sources first. |
| **Stop** | End the session, return the radio to Windows and restore the previous speaker mute state. |
| **File → Exit OpenASHA** | Stop listening and close the tray app. |

## Audio sources

With the listener stopped, open **Settings → Audio sources**.

### Direct playback

The default mode connects straight to the hearing aids. If another device has the audio channels, the aids can refuse the PC request. For **Aids busy**, pause playback on both devices, wait a few seconds and press Play on Windows. Choose **Resume on PC** if needed. Keep existing pairings.

To listen elsewhere, start audio on the other device. If both hearing aids drop their PC connections, OpenASHA releases the radio and tries to pause a single active Windows player. If the aids stay with Windows, choose **Release audio**. Multiple Windows players or games without pause controls may need manual attention. The other source can also continue playing through its own speakers.

A new Play request from a Windows media player can switch back. **Switch for game and app audio** also reacts to sustained application sound after a quiet interval. Turn it off if background apps interrupt listening.

### Optional remote Pause

OpenASHA can ask one selected phone or player to pause before the PC connects. This requires a Windows pairing and permission to use Apple Media Service or Bluetooth Generic Media Control Service. Support for the latter is experimental. Availability depends on the player and its permissions.

1. Under **Media remote**, choose **Find remotes**. To replace an existing selection, choose **Forget remote** first.
2. Select **Enable remote** beside the intended device and review the confirmation. Setup sends no Pause command.
3. Use **Check remote** to verify access. **Pause remote media before connecting** controls future Pause requests. **Forget remote** removes the selection without removing Windows pairings.

If a remote is unavailable, select **Retry remote**. To bypass the remote for one attempt, pause the other player and select **Use PC once**. Remote commands need Windows Bluetooth, which is unavailable while OpenASHA streams. OpenASHA cannot manage calls or force another device to give up the aids.

## Startup and Xbox mode

Under **Settings → Open settings**, select **Dashboard** or **Tray only** at sign-in. Select a saved pair and enable **Connect on startup** to start listening automatically.

**Wait for Windows audio** defers connecting until playback begins. In direct mode, **Wait for playback at startup** also defers automatic connections by default. For immediate direct connection, first clear **Wait for Windows audio**, then clear **Wait for playback at startup**. The built-in speakers stay muted while the listener waits.

For Xbox mode on a Windows handheld, select **Dashboard** and leave **Minimize to tray** off to keep OpenASHA in Task View. In **Settings → Windows startup apps**, select **Start at log in** where available. If Windows waits for the desktop, enable **Xbox mode sign-in task**. This starts OpenASHA eight seconds after sign-in, including on battery power. Selecting **Off** at sign-in removes the task and shortcut.

## Tray and keyboard

Click the hearing-aid icon by the clock for quick controls. Right-click for status, battery readings, playback commands, settings and **Exit OpenASHA**. Check the arrow by the clock for hidden icons. **File → Hide to tray** leaves the app running.

A green icon means connected, blue means released and grey means idle. Amber can indicate a pending action, low battery or an unavailable remote. Red means the app needs attention. Hover over the icon for text, especially in high contrast mode. The taskbar preview also offers the main playback action, mute and settings.

| Shortcut | Action |
| --- | --- |
| Ctrl+1, Ctrl+2, Ctrl+3 | Playback, Hearing aids, Settings |
| Ctrl+N, F2 | Add hearing aids, rename the selected set |
| Ctrl+M | Mute or unmute |
| Ctrl+Shift+Q | Quick controls |
| F1, Ctrl+Q | Open this guide, exit the app |

## Device details

Open **View → Device details** before the next session to inspect the most recent counters.

- **Frames** counts frames submitted to the radio. **Active** counts frames with nonzero samples. **Missed** counts skips when an open channel has no credits.
- Windows sends a frame every 20 ms. **Dropped frames** counts discarded blocks in the capture queue. **Mono frames** counts intervals with only one aid available.
- **Release links (ms)**, **Pause (ms)** and **Restore Bluetooth (ms)** show the last measured switch. Pause can overlap cleanup. The times exclude the interval between tapping Play on a different device and the PC detecting the switch.

## Recovery and removal

1. Pause media and stop all listeners. If Windows Bluetooth stays unavailable, choose **Help → Setup and recovery → Restore Bluetooth**. Check the speaker level and mute state before resuming.
2. To skip automatic connection, exit all copies and start `OpenASHA.exe --setup`. After an interrupted session, a normal connection can attempt one automatic repair of OpenASHA's own temporary radio binding.
3. Before uninstalling, turn sign-in **Off**. Use **Remove helper** only if no other copy relies on the service. Services originally installed by 0.1.x require the original maintenance utility.
4. Exit and uninstall through Windows Installed apps. The MSI leaves local pairing records and the separate service in place.

## Privacy and licensing

Keep `build\exclusive` beside the app private. It contains pairing records, names and preferences. Windows protects pairing secrets and the saved media remote with your user account. WebView2 stores its local profile under `%LOCALAPPDATA%\OpenASHA\WebView2`.

OpenASHA uses the MIT licence. See LICENSE.txt and THIRD_PARTY.txt. Project support and source are available at [OpenASHA on GitHub](https://github.com/rhematt/OpenASHA).
