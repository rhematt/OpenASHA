# Install and use OpenASHA

## Before you start

Use a supported Windows 11 x64 system and a binaural ASHA set. Review the [hardware requirements](compatibility.md). Keep a wired keyboard, mouse or the device's built-in controls available. OpenASHA takes exclusive control of the supported Bluetooth radio while looking for or connecting to hearing aids.

Use a maintained 64-bit Python 3.11 installation with pip. Setup finds it with the Windows Python launcher or `python.exe` on `PATH`. Python.org's 3.11 Windows installers end at 3.11.9. Later upstream 3.11 security fixes ship as source releases. Check which interpreter setup would use in PowerShell. [Python 3.11 release status](https://peps.python.org/pep-0664/).

```powershell
py -3.11-64 --version
# For Python on PATH
python -c "import struct, sys; print(sys.version.split()[0], struct.calcsize('P') * 8)"
```

## Install the release

1. Download `OpenASHA-Windows-x64.msi` from [GitHub Releases](https://github.com/rhematt/OpenASHA/releases). Download the matching `.sha256` file and compare it with the hash reported by PowerShell. If you choose the portable ZIP, use its matching checksum.

   ```powershell
   Get-FileHash -Algorithm SHA256 -LiteralPath .\OpenASHA-Windows-x64.msi
   ```

2. If an earlier copy is running, pause your media and choose **Stop**, then **Exit** in the tray menu. Double-click the MSI. Follow the setup wizard to review the license, choose whether the dashboard opens at sign-in, and select **Install**. The wizard installs to `%LOCALAPPDATA%\Programs\OpenASHA` for your Windows account.
3. Choose **Finish** to open the app, or launch **OpenASHA** from Start. For the portable ZIP, extract the entire ZIP to a short path you can write to and open **OpenASHA.exe** there.
4. Set the built-in speakers as your default Windows output. On first use, choose **Yes** when OpenASHA offers to prepare playback. The app checks your Bluetooth adapter and speakers, downloads hash-checked Python packages and asks Windows for administrator approval to register the Bluetooth helper. Use **Set up hearing aids** from Start if you need to retry. This step does not start audio or change your pairings.
5. When setup finishes, select your saved set or add a pair. On an upgrade, your existing helper and saved hearing aids can be reused.

This release uses the signed drivers already staged on the system. The installation does not require building, signing or installing a custom kernel driver. The release executables are unsigned Windows user-mode programs. If Windows or your organization blocks them, consult your administrator's software policy. For a setup error, check [compatibility and recovery](troubleshooting.md) before trying again.

## Pair a new set

1. Stop streaming if a set is connected. Open the hearing-aid picker, then choose **Add hearing aids**.
2. Set both aids to pairing mode as described by their manufacturer. Pause playback on nearby devices that might hold either aid's audio connection.
3. Choose **Scan for hearing aids**. Wait for both aids to appear as one set and select it.
4. Enter a name of up to 40 characters that is unique among your saved sets. Choose **Pair and save**. OpenASHA verifies the left and right aids over encrypted links.
5. Select the saved set and choose **Connect**. Once both aids are ready, start some familiar audio at a low level and adjust the app volume.

To rename or remove a set, stop streaming and open **Hearing aids** from the set name. **Rename** changes the display label on this PC. **Remove** asks you to confirm before deleting OpenASHA's local pairing records. Your hearing-aid name and pairings held by Windows, your phone and other devices stay as they are. To use a removed set with OpenASHA again, add it in pairing mode.

## Everyday controls

- **Connect** acquires the radio and connects to the selected set. **Wait for audio** delays radio acquisition until Windows applications produce sound. You may miss the beginning of playback.
- **Release to phone** returns the Bluetooth radio to Windows so an aid can be used elsewhere. Pause the other device before **Resume on PC**.
- By default, closing the dashboard hides it in the Windows notification area. Playback continues. Open the full dashboard from Start or select the set name at the top of the quick controls.
- **Stop** closes the stream, returns the Bluetooth radio and restores the speaker state. To quit the app completely, choose **Exit** from the quick controls. Pause media before **Stop** or **Exit**. Another output or a changed routing setting can play sound through speakers.
- Use **Volume mixer** to check that your game or media player's Windows audio session is unmuted. Keep OpenASHA at a low level at the start of each session and raise volume gradually. The top of the slider passes the full input signal.
- For calls and chat, select your usual Windows microphone. OpenASHA supplies hearing-aid playback over ASHA.

### Notification area

Click or right-click the hearing aid icon for quick controls. Select the set name or arrow to open the dashboard. Press **Escape** or click outside to dismiss the panel. If Windows hides the icon, look under the overflow arrow in the notification area.

| Icon | Meaning |
| --- | --- |
| Grey hearing aid | Idle or waiting for Windows playback |
| Green with a check | Connected and ready for audio |
| Amber with a triangle | Connecting, restoring Bluetooth, reconnecting one side, or a battery at 20% or below |
| Red with a cross | An error needs attention. Open the panel to see the message. |
| Blue with a phone | OpenASHA released the hearing aids for use elsewhere |

Hover over the icon for the current status. When available, the panel shows battery percentages and left and right audio levels. The volume slider and mute button adjust the same stream as the main dashboard. **Stop** returns the radio to Windows. **Exit** also closes the app.

### Optional iPhone media priority

Open quick controls and choose **iPhone priority** while the radio belongs to Windows. Select the already paired iPhone from the setup prompt. The feature uses Apple Media Service to ask that phone to pause before OpenASHA takes the radio. When the aids leave the PC, OpenASHA can ask a supported Windows player to pause. Use **Release to phone** and **Resume on PC** when an app cannot provide media controls. Calls do not trigger media priority. [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/).

## OpenASHA settings

Select the gear on the dashboard or in the tray panel. Changes save immediately for this installation and user.

| Setting | Choices |
| --- | --- |
| At sign-in | **Dashboard** opens a window, **Tray only** starts hidden, and **Off** removes this installation’s sign-in shortcut. You can always open OpenASHA from Start. |
| When minimized | **Task View** keeps the window in the app switcher. **Tray** hides it until you reopen it. |
| When closed | **Tray** keeps playback running. **Exit** stops playback and restores Bluetooth before quitting. Pause media first. |
| Connect on startup | Starts a connection when OpenASHA launches with the selected set. Off by default. Requires a saved left and right aid and completed setup. |
| Wait for Windows audio | Delays taking the radio until a Windows app produces audio. Applies to both manual and automatic connections. This is also **Wait for audio** on the dashboard. |

Enable **Connect on startup** while the set you want is selected. This choice applies to one set at a time. If a different set is selected, or either aid’s saved pairing is missing, OpenASHA stays idle. Removing the chosen set clears the preference.

**Other Bluetooth devices on this radio disconnect when OpenASHA takes control.** Automatic connection uses the same volume, speaker mute and iPhone priority behaviour as **Connect**. It can pause phone playback. With **Wait for Windows audio** enabled the speaker mute still starts immediately. Even a system sound may trigger the switch.

**Stop** ends the session. Opening the dashboard again leaves it stopped. To skip automatic connection on a fresh launch, open **Set up hearing aids** from Start, then turn off **Connect on startup** in Settings.

Use **iPhone priority** to manage media handoff. If Bluetooth stays unavailable after stopping, choose **Restore Bluetooth**. Windows asks for approval before the app restores the original driver. The app will not attempt this while streaming.

Window and playback preferences live in `build\exclusive\preferences.ini`. Startup uses the current Windows account’s OpenASHA shortcut. If another installation owns that shortcut, this copy leaves it alone.

## Launch in Xbox mode

1. In OpenASHA settings, choose **Dashboard** under **At sign-in** and **Task View** under **When minimized**.
2. Select **Windows startup**. On handhelds with an Xbox startup menu, set **OpenASHA** to **Start at log in**. Windows can defer other startup choices until you switch to the desktop. Check this once after installing or re-enabling startup.
3. For hands-free startup, select your hearing aids and enable **Connect on startup**. Leave **Wait for Windows audio** off to connect immediately. You can switch back to your game without closing the dashboard.
4. At your next Xbox mode sign-in, OpenASHA will try to connect once Windows audio and Bluetooth are ready. Swipe up for Task View if you want to check the status, stop or retry. If you prefer to connect manually, leave **Connect on startup** off and select **Connect** from the dashboard.

Each game's sound still depends on its routing and capture support. [Microsoft’s guide to Xbox mode and startup](https://support.microsoft.com/en-us/servicing/os/windows/docs/2025/10/windows-gaming-full-screen-experience).

## Remove or update

1. Pause media, choose **Stop** and wait for Windows Bluetooth to return. To forget your local bonds, use **Remove** on each set while streaming is stopped. Then choose **Exit** from the tray menu.
2. To remove the independent Bluetooth helper, run **Remove hearing aid helper.cmd** from the app folder and approve the UAC prompt. Do this before uninstalling the app so the removal script remains available.
3. For the MSI, remove **OpenASHA** from **Settings → Apps → Installed apps**. This removes the app and its installed shortcuts, preserving per-user saved-set data. For the portable ZIP, remove your Startup shortcut and delete the extracted folder after preserving any sets you want to keep.
4. For an update, exit OpenASHA first and keep a private copy of your profile files until the new version works. Use the matching helper from the new release if setup calls for a helper update.

To carry an existing set between app folders on the same PC and Windows account, exit both copies first. Copy the saved set's data under `build\exclusive` from the old app folder into the new one. The default set has `left-bond.dpapi`, `right-bond.dpapi` and, if renamed, `default-name.txt`. Other sets live in `pairs`. The optional `selected-set.txt` stores the selected set. Keep those files and any backup private.

If Bluetooth is unavailable after a session, [restore the radio first](troubleshooting.md#bluetooth-did-not-return-after-stop).
