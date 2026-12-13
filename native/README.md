# OpenASHA Native 0.2.3 preview 1

Play Windows audio through a pair of ASHA hearing aids. The app uses the built-in Bluetooth adapter and the existing Windows audio output. Calls use the microphone selected in Windows Sound.

**While connected, other devices on this Bluetooth radio disconnect.** Keep touch controls or a wired keyboard available. Pause playback before stopping OpenASHA because sound can return to the speakers.

## Requirements

- Windows 11 x64 with a MediaTek MT7922 Bluetooth USB function matching `USB\VID_0489&PID_E0F5&MI_00`. The original Windows driver and WinUSB must both be available.
- Two ASHA hearing aids with encrypted connections, 20 ms timing and 16 kHz G.722 playback. Oticon Real 1 was used for development.
- Shared Windows audio with the built-in speakers selected. Protected media and exclusive-mode output may be unavailable.

## Install or update

1. Verify the MSI or ZIP checksum. Exit OpenASHA through **File → Exit OpenASHA** before updating. Keep the ZIP contents together in a writable folder. The MSI installs for your Windows account.
2. Open **Help → Setup and recovery** and select **Run checks**. Select **Set up helper** on a new installation or after upgrading from an older release. Windows requests administrator approval if the Bluetooth helper needs installing or updating. The MSI leaves the system service unchanged.
3. For an existing 0.2.x installation, keep the same installation folder. To migrate from 0.1.x, choose **File → Copy saved pairs** before removing the old app. Set up phone priority and startup separately.
4. For a new set, choose **File → Add hearing aids**. Place both aids in pairing mode, scan, confirm the pair and give it a name. Scanning temporarily disconnects other devices on the same radio.

## Listen

Choose **Connect**, then start audio at a low level. OpenASHA mutes the speakers and starts at up to 30% volume. The slider and volume buttons adjust the hearing aids. A dash in place of a battery reading means the level is unavailable.

Pause the source, choose **Stop** and wait for **Disconnected**. If Bluetooth is unavailable, see **Recovery and removal** below.

## Everyday controls

| Where | What you can do |
| --- | --- |
| Playback | Connect, stop, mute, change listening volume, check batteries or release to the phone. See **View → Device details** for signal strength and delivery statistics. |
| Hearing aids | Select, rename or remove a local pair. Removing a pair deletes the local records and can require pairing again. |
| Settings | Configure sign-in, automatic connection, playback trigger, window behaviour and phone priority. The Settings menu also opens Windows Sound and the volume mixer. |
| Notification area | Click the hearing aid icon for quick controls. Right-click for playback commands, battery levels, hearing aids, settings and exit. Select the status to open the dashboard or the battery line for details. |
| Taskbar | Keep the dashboard open or minimized. Hover over its icon to connect or stop, mute or unmute, or open Settings. A badge indicates the current state. |

The tray icon is grey while disconnected, amber while waiting or switching, green while listening, blue after release to a phone and red when attention is needed. Amber also warns of a connected aid at or below 20%. Hover over the icon for status, left and right batteries and listening volume.

If you cannot see the icon, check **Show hidden icons** by the Windows clock. Use **Settings → Taskbar settings** to choose whether Windows keeps it visible. **File → Hide to tray** hides the dashboard. Opening OpenASHA Native again brings back the same window. **File → Exit OpenASHA** stops the listener and closes it. Choose how minimize and close behave under **Settings → Taskbar and tray**.

### Menu and keyboard

| Shortcut | Command |
| --- | --- |
| Alt+F, Alt+E, Alt+V, Alt+P, Alt+S, Alt+H | Open File, Edit, View, Playback, Settings or Help. |
| Ctrl+1, Ctrl+2, Ctrl+3 | Show Playback, Hearing aids or Settings. |
| Ctrl+N, F2 | Add hearing aids or rename the selected pair. The Edit menu works on the name field. |
| Ctrl+M | Mute or unmute streaming. |
| Ctrl+Shift+Q, Shift+F10 | Show quick controls or the tray menu. In a name field, Shift+F10 opens the text editing menu. |
| F1, Ctrl+Q | Open this guide or exit OpenASHA Native. |

Use Tab, Shift+Tab and Space to navigate. Escape goes back. With an XInput controller in the foreground, use up and down to move focus, A to activate, B to go back and left or right on the volume slider. Keep a non-Bluetooth control available.

## Checking playback timing

If audio breaks up, open **View → Device details** before starting another connection. The latest session counters stay in memory after a disconnect. OpenASHA does not save the audio.

**Sent** counts frames submitted to the radio. **With audio** counts frames containing nonzero samples. **Peak** shows the peak digital sample value.

The target interval is 20 ms. **Gaps ≥30 ms** counts longer intervals between send attempts. **Dropped** counts discarded 20 ms blocks from the Windows capture queue. **Missed** counts skips caused by an open channel running out of credits. **Mono frames** counts intervals with only one aid available. These counters describe the PC side of the link.

**Audio scheduling** and **Precise timer** show that Windows accepted the timing requests. **Mute check gap** shows the longest observed age of a speaker confirmation. **Rechecks** counts direct checks of the original speaker after a delayed confirmation. If the guard stops, the output changes or mute cannot be verified, playback stops. Pause the source before reconnecting because sound can return to the speakers.

## Startup in Xbox mode

In **Settings → Open settings**, choose **Dashboard** at sign-in. Leave **Minimize to tray** off to keep OpenASHA in Task View. Use **Settings → Windows startup apps** to select **Start at log in** where available.

If OpenASHA opens only after switching to the desktop, enable **Xbox mode sign-in task**. This runs OpenASHA eight seconds after sign-in under your Windows account, including on battery power. It requires the Dashboard or Tray only startup shortcut. Selecting **Off** removes the task and shortcut.

Enable **Connect on startup** for the selected pair. **Wait for Windows audio** delays taking the radio until audio starts. Speakers stay muted while waiting. System alerts can trigger a connection. To skip automatic connection once, exit OpenASHA and launch it with `--setup`.

## iPhone priority

1. Pair the iPhone with Windows. Stop the listener, start media on the phone and select **iPhone priority → Find paired iPhone**.
2. Check the phone name before choosing **Pause and enable**. This lets OpenASHA pause playback on the selected iPhone when connecting. **Check iPhone** checks for the controls without pausing media.
3. To listen on the phone, select **Release to phone**. If both aids disconnect, OpenASHA releases the radio. Pressing Play in a Windows media app can request a return. Select **Resume on PC** for a manual return.

If the phone is unavailable, check Bluetooth and choose **Retry iPhone**. To skip phone control for one connection, pause the phone first and confirm **Use PC once**. Wait for any phone call to end. OpenASHA uses Apple Media Service for playback control. It cannot answer calls, control other sources or guarantee automatic handoff.

## Recovery and removal

The updated helper returns the adapter to Windows during shutdown. If interrupted, the next connection checks for OpenASHA's own WinUSB registration and attempts one restore before connecting.

1. Pause media and stop all copies of OpenASHA. For manual recovery, use **Help → Setup and recovery → Restore Bluetooth**. Check speaker level and mute before playing audio again.
2. Before uninstalling, set **At sign-in** to **Off**. Select **Remove helper** only if no other copy uses the service. For a helper originally installed by 0.1.x, see [service maintenance](https://github.com/rhematt/OpenASHA/blob/v0.2.3-preview.1/native/service/README.md#maintenance-and-recovery).
3. Exit OpenASHA, then uninstall it from Windows Installed apps. The MSI preserves local pairings and the system helper.

## Privacy and licensing

Pairing keys and the approved phone identity use Windows DPAPI for the current user. Names and preferences are stored locally. Keep the `build\exclusive` folder beside the executable private. OpenASHA does not save audio or send telemetry.

OpenASHA is MIT licensed. See LICENSE.txt, THIRD_PARTY.txt and the [release source](https://github.com/rhematt/OpenASHA/tree/v0.2.3-preview.1).
