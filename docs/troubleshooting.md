# Troubleshooting

Pause private media before stopping or recovering OpenASHA. Keep touch or a wired input available. Never delete pairings as a first troubleshooting step.

## Bluetooth devices stopped working

During a listening session OpenASHA takes exclusive control of its supported radio. Pause media, choose **Stop** and wait for **Disconnected**. Check whether Windows Bluetooth has returned. If necessary, choose **Help → Setup and recovery → Restore Bluetooth** and review the elevation prompt. Check the original driver, speaker level and mute state before resuming media.

After an interrupted shutdown, the updated helper can restore its own WinUSB binding on the next connection. For error 4319, restore Bluetooth first, then run **Set up helper** to check for an older helper.

If the dashboard immediately reconnects, exit the app through its tray menu and open the installed copy from PowerShell.

~~~powershell
& "$env:LOCALAPPDATA\Programs\OpenASHA Native\OpenASHA.exe" --setup
~~~

This suppresses automatic connection for this launch. An already running instance only gets activated. A portable copy uses its own installation path. Do not replace USB drivers manually or remove other Bluetooth devices.

## Connected but silent

1. Keep built-in speakers selected as the default multimedia output. There is no separate OpenASHA sound device. Check the media application in Windows Volume mixer and check the OpenASHA slider. Speaker mute during listening is part of speaker protection.
2. Use quiet, familiar audio that allows loopback capture. Check **View → Device details**. If **With audio** stays at zero, investigate capture, muted media and routing. If **Missed** rises, check radio conditions, distance and interference. A rising **Sent** count alone does not confirm sound.
3. If a phone is playing, pause it and check the status. Use **Resume on PC** if the session was released. Avoid repeated pairing attempts. A short silent interval can stop the ASHA stream while the app is still connected.

## Startup, tray and phone

| Symptom | Check |
| --- | --- |
| The app appears only after switching to desktop | In Windows **Apps → Startup**, choose **Start at log in** for **OpenASHA Native** where available. Enable **Xbox mode sign-in task** in OpenASHA if the desktop shortcut starts too late. See [Xbox mode startup](setup.md#xbox-mode-startup). |
| No dashboard in Task View | Choose **Dashboard** at sign-in and clear **Minimize to tray**. Reopen the same app to bring the window back. |
| Missing tray icon | Check hidden icons by the clock and Windows taskbar settings. Use **View → Quick controls** in the app. |
| Two apps at sign-in | Turn off the legacy or portable copy's startup. Keep one shortcut pointing to the installation that holds your profile. |
| Pair appears missing after updating | Check the installation folder and Windows account. Use **File → Copy saved pairs** while the old installation is still present. Never post a pairing record. |
| Phone pause fails | Choose **Retry iPhone** or stop listening and select **iPhone priority → Check iPhone**. If the phone changed, turn priority off and select the phone again. |
| Battery shows a dash | The reading is unavailable. Check both sides after reconnecting. A dash does not mean an empty battery. |

## Installer errors

- **1603 with error 2228 at AppSearch** in the 0.2.1 MSI is a missing Windows Installer database table. Use [0.2.3 preview 1](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.3-preview.1) or its ZIP. Other 1603 failures can have other causes.
- **1601** means this process could not use Windows Installer. Try the MSI in your normal Windows desktop session. Do not disable security protections.
- **Old helper still present** is expected after removing the old app. Native can reuse the original **OpenASHA.Radio** service. See [service maintenance](../native/service/README.md#maintenance-and-recovery).

If a problem persists, [open an issue](https://github.com/rhematt/OpenASHA/issues/new/choose) with the package version, Windows build, adapter model, last visible status and whether Bluetooth returned. Omit personal names, IDs, raw logs, media content and protected files. [Report security issues privately](../SECURITY.md).
