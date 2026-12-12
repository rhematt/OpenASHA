# OpenASHA Native 0.2.0 preview

Route Windows application audio to a pair of ASHA hearing aids. The native preview uses Rust and C. The MSI and portable ZIP contain two executables and three text files. They need no Python installation, .NET desktop application or separately installed codec.

**This preview takes exclusive control of one Bluetooth radio while connected.** Other devices on that radio disconnect temporarily. Use a touchscreen, built-in controls or a wired keyboard. Keep the built-in speakers selected as your default Windows output. Pause private media before disconnecting, as sound can return to the speakers.

## Supported configuration

- Windows 11 x64, one MediaTek MT7922 Bluetooth USB function with hardware ID `USB\VID_0489&PID_E0F5&MI_00` and compatible OEM and WinUSB drivers.
- Two ASHA hearing aids that accept encrypted connections, 20 ms timing and 16 kHz stereo G.722 playback. Development hardware uses Oticon Real 1.
- Ordinary Windows media that permits process loopback capture. Protected media, unusual routing and exclusive-mode output may prevent playback.
- ASHA is playback only. Select a Windows microphone for calls. OpenASHA does not add a Windows Sound output endpoint, implement Apple audio streaming or change hearing aid fitting parameters.

## Install and connect

1. Verify the download against its SHA-256 checksum. Run the per-user MSI wizard or extract the ZIP into its own writable folder. These preview binaries are unsigned. Do not overwrite the previous OpenASHA installation.
2. Stop the previous listener. Open **OpenASHA Native**. Choose **Device setup** or **Settings → Setup and recovery → Run checks**. The check leaves Bluetooth and speaker volume alone. If no compatible helper exists, use **Set up helper** and review the Windows administrator prompt.
3. Under **Hearing aids**, use **Copy saved pairs** to copy protected records from the earlier per-user installation. The originals stay in place. The two apps share the physical radio and service. Run only one listening session at a time.
4. For a new set, put both aids into pairing mode in a trusted environment and choose **Add hearing aids → Find hearing aids**. Review the matched pair, choose a name and select **Pair and save**. Discovery is separate from pairing. New enrollment requires LE Secure Connections Just Works. If only the left record was saved, scan again to finish the pair.
5. Under **Playback**, choose **Connect**. The initial volume is capped at 30%. Start familiar audio quietly and raise the slider gradually. Volume changes affect streaming only. Each battery reading belongs to the indicated ear. A dash means the reading is unavailable.
6. Pause the source and choose **Stop** to release the radio. Wait for **Disconnected**. If Bluetooth does not return, use the recovery steps below.

## Everyday controls

| Where | What you can do |
| --- | --- |
| Playback | Connect, stop, mute, change listening volume, see battery and signal, release to phone, open Device details, Volume mixer or Sound settings. |
| Hearing aids | Select, rename or remove a local pair. Removing a pair deletes the preview's local records and can require pairing again. |
| Settings | Configure sign-in, automatic connection, playback trigger, window behaviour, phone priority and maintenance. |
| Notification area | Click or right-click the hearing aid icon for quick controls. Grey means disconnected, amber means a transition or release, green means connected and red means an error. Open the dashboard for details. |

Use Tab, Shift+Tab and Space to navigate. Escape goes back. With an XInput controller in the foreground, use up and down to move focus, A to activate, B to go back and left or right on the volume slider. Keep a non-Bluetooth control available.

## Startup in Xbox mode

Choose **Dashboard** under **Settings → At sign-in**, then use **Windows startup** to select **Start at log in** where available. Keep **Hide from Task View when minimized** off so you can swipe up to find the window. **Tray only** starts hidden and **Off** disables this preview's sign-in shortcut.

Only enable sign-in and **Connect on startup** in one edition. The automatic connection is tied to the chosen saved set. **Wait for Windows audio** delays taking the Bluetooth radio until Windows produces sound. Speaker mute starts while waiting. System alerts may trigger the connection. Stop keeps the app disconnected until you connect manually or start a fresh process. Launch with `--setup` to skip automatic connection and open recovery.

## iPhone priority

Pair the phone in Windows first. With OpenASHA stopped, start media on the phone, open **Settings → iPhone priority** and select **Find paired iPhone**. Confirm the named device before testing Pause. This enables Apple Media Service control for the selected phone. It can request Pause but never starts phone playback or handles calls. A disconnect from both aids can release the PC session. A new Windows media playback event can request a return. Use **Resume on PC** for manual control. App support and reconnection times vary.

## Recovery and removal

1. Pause media and stop the listener. If another edition is active, stop that listener too.
2. If Bluetooth is unavailable, use **Settings → Setup and recovery → Restore Bluetooth**. Windows may request administrator approval. Verify the original adapter in Device Manager and check speaker volume and mute before playing audio.
3. To uninstall, turn off the preview's sign-in shortcut. **Remove helper** applies only to a native service installed by this edition. Keep the service if the original app still uses it. Use the original app's maintenance tools for an older service.
4. Exit through Settings or the tray and remove **OpenASHA Native** from Windows Installed apps. The MSI preserves locally saved pairs and the machine-wide helper.

## Privacy and validation

Pairing keys and the approved phone identity use current-user Windows DPAPI. Names and preferences are local metadata. The preview keeps its profiles under `build\exclusive` beside its executable. Keep these files private. The app does not store captured audio or send telemetry.

On the reference Windows 11 handheld the native app imported an existing encrypted pair, connected both aids and displayed two battery readings. The listener confirmed a four-second Windows melody in both ears at 30%. Stop restored Windows Bluetooth. This trial used the existing service. It did not cover a fresh broker installation, new over-the-air enrollment, long playback, phone switching, an Xbox-mode sign-in or installation and repair through the new MSI wizard.

Under **Device details**, Sent counts frames submitted to the radio, With audio counts frames with nonzero samples, and Missed counts unavailable channel credits. These counters include all Windows sounds in the session. The input and per-ear peaks are PCM sample magnitudes. They do not measure acoustic loudness.

## Source and licensing

See the [native source](https://github.com/rhematt/OpenASHA/tree/native/rust-c/native) for build instructions, validation results and component documents. The app is MIT licensed. The binary package includes third-party licenses and notices in THIRD_PARTY.txt.
