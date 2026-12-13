# Troubleshooting

These steps cover 0.2.7 preview 1. For the previous preview, use [v0.2.3 troubleshooting](https://github.com/rhematt/OpenASHA/blob/v0.2.3-preview.1/docs/troubleshooting.md).

Pause private media before stopping or recovering OpenASHA. Keep touch or a wired input available. Never delete pairings as a first troubleshooting step.

## Bluetooth devices stopped working

During a listening session OpenASHA takes exclusive control of its supported radio. Pause media, choose **Stop** and wait for **Connect** to return. Check whether Windows Bluetooth has returned. If necessary, choose **Help → Setup and recovery → Restore Bluetooth** and review the elevation prompt. Check the original driver, speaker level and mute state before resuming media.

After an interrupted shutdown, the updated helper can restore its own WinUSB binding on the next connection. For error 4319, check whether Windows Bluetooth is already active. If the radio is still using WinUSB, restore Bluetooth before updating an older helper through **Set up helper**. If Windows Bluetooth is active, close other apps using the radio and retry. This code alone cannot identify a competing program.

If the dashboard immediately reconnects, exit the app through its tray menu and open the installed copy from PowerShell.

~~~powershell
& "$env:LOCALAPPDATA\Programs\OpenASHA Native\OpenASHA.exe" --setup
~~~

This suppresses automatic connection for this launch. An already running instance only gets activated. A portable copy uses its own installation path. Do not replace USB drivers manually or remove other Bluetooth devices.

## Aids busy

In one [hardware trial](../native/VALIDATION.md), an aid refused a channel request with L2CAP result `0x0004` while a phone was streaming. That result means no channel resources were available. It does not identify the competing source.

1. Pause audio on the PC and any phone or tablet using the aids. Leave them paired and keep Bluetooth on.
2. Wait a few seconds, then press Play once in your Windows player.
3. If the audio stays released, choose **Resume on PC**. If you already stopped, choose **Connect**.
4. If the aids still refuse, stop the listener and let Windows Bluetooth return. Save the error code and the step where playback stopped for a report.

## Connected but silent

1. Keep built-in speakers selected as the default multimedia output. There is no separate OpenASHA sound device. Check the media application in Windows Volume mixer and check the OpenASHA slider. Speaker mute during listening is part of speaker protection.
2. Use quiet, familiar audio that allows loopback capture. Check **View → Device details**. If **Active** stays at zero, investigate capture, muted media and routing. If **Missed** rises, check radio conditions, distance and interference. A rising **Frames** count alone does not confirm sound.
3. If a phone is playing, pause it and check the status. Use **Resume on PC** if the session was released. Avoid repeated pairing attempts. A short silent interval can stop the ASHA stream while the app is still connected.

## Switching sources

| Symptom | Try this |
| --- | --- |
| Another device keeps playing when I press Connect | Direct mode cannot pause that device. Pause it yourself or configure [a media remote](../native/README.md#optional-remote-pause) if the player supports it. |
| No remote appears | With OpenASHA stopped, check that the device is paired to Windows and offers Apple Media Service or Generic Media Control Service. Direct mode works without either service. |
| Remote Pause failed | Use **Retry remote**. To continue without it, pause the other player and choose **Use PC once**. With the listener stopped, select **Settings → Audio sources → Check remote**. |
| Windows kept playing | Multiple active players or an app without Windows media controls may require a manual pause. A game may continue even after you choose **Release audio**. |
| A game did not switch back | Enable **Switch for game and app audio**. After release, allow a quiet interval before starting sound. Use **Resume on PC** for continuous game audio. |
| A background app keeps interrupting | Disable **Switch for game and app audio**. Media players can still request a switch through Windows playback controls. |

## Startup and tray

| Symptom | Check |
| --- | --- |
| The app appears only after switching to desktop | In Windows **Apps → Startup**, choose **Start at log in** for **OpenASHA Native** where available. Enable **Xbox mode sign-in task** in OpenASHA if the desktop shortcut starts too late. See [Xbox mode startup](setup.md#xbox-mode-startup). |
| No dashboard in Task View | Choose **Dashboard** at sign-in and clear **Minimize to tray**. Reopen the same app to bring the window back. |
| Missing tray icon | Check hidden icons by the clock and Windows taskbar settings. Use **View → Quick controls** in the app. |
| Two apps at sign-in | Turn off the legacy or portable copy's startup. Keep one shortcut pointing to the installation that holds your profile. |
| Pair appears missing after updating | Check the installation folder and Windows account. Use **File → Copy saved pairs** while the old installation is still present. Never post a pairing record. |
| Dashboard fails to load | Check the [WebView2 Evergreen Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) and write access to `%LOCALAPPDATA%\OpenASHA\WebView2`. The 0.2.7 preview waits for the dashboard before auto-connecting. |
| Battery shows a dash | The reading is unavailable. Check both sides after reconnecting. A dash does not mean an empty battery. |

## Installer errors

- **1603 with error 2228 at AppSearch** in the 0.2.1 MSI is a missing Windows Installer database table. Use [0.2.3 preview 1](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.3-preview.1) or its ZIP. Other 1603 failures can have other causes.
- **1601** means this process could not use Windows Installer. Try the MSI in your normal Windows desktop session. Do not disable security protections.
- **Old helper still present** is expected after removing the old app. Native can reuse the original **OpenASHA.Radio** service. See [service maintenance](../native/service/README.md#maintenance-and-recovery).

If a problem persists, [open an issue](https://github.com/rhematt/OpenASHA/issues/new/choose) with the package version, Windows build, adapter model, last visible status and whether Bluetooth returned. For switching issues, include the source mode and which player started first. Omit personal names, IDs, raw logs, media content and protected files. [Report security issues privately](../SECURITY.md).
