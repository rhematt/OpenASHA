# Troubleshooting

## OpenASHA is missing from Xbox Task View

Choose **Dashboard** and **Task View** in [OpenASHA settings](setup.md#openasha-settings). Check **Start at log in** under Windows startup. Closing the window hides it by default. Switch to the game or minimize the window instead.

If an update still shows an old window or tray menu, pause media, stop playback, and select **Exit** in the tray panel. Reopen OpenASHA from Start. Settings displays the running version.

## Setup cannot find a compatible Bluetooth radio

Check the [required hardware ID](compatibility.md) and confirm the manufacturer Bluetooth driver is loaded. Re-enable Bluetooth if it is off. Use the PC maker's driver download or Windows Update for the original driver. Keep a wired input method available when installing or using the helper.

If setup cannot find the WinUSB or OEM package, keep the error and use the [issue guide](../CONTRIBUTING.md). The helper only changes the binding when it can identify the supported USB function and the path to restoration.

## Setup reports WinError 206

Windows can reject a package path if the portable app is inside a long chain of folders. Extract a fresh ZIP under a short path, such as `%USERPROFILE%\OpenASHA`, and run the setup script from there. If you have already saved hearing aids in the old location, follow the [profile migration steps](setup.md#remove-or-update).

## No hearing-aid set appears

1. Confirm both aids support ASHA. Put them in the manufacturer's pairing mode and start the scan promptly.
2. Pause audio on other devices that use the aids. Keep both aids close to the PC.
3. Return to **Hearing aids** and retry the scan. Both sides must advertise as one set before OpenASHA offers to pair them.
4. For a previously saved set, use **Connect** before pairing again. If the keys were cleared on either aid or you replaced one side, remove the saved OpenASHA set and add both again.

An ASHA device name is only a label. OpenASHA checks the sides and the set identifier before opening the stream.

## Connected with no sound

Choose the built-in speakers as the default Windows output. In **Settings → System → Sound → Volume mixer**, check that the app playing sound is unmuted and using the default output. Leave OpenASHA's speaker guard in control of the physical speaker endpoint. Verify OpenASHA is set above zero and check its left and right meters. Meter activity confirms input to the listener. It cannot confirm audible output.

Start familiar, locally playable media at a low level. If that works and a particular app stays silent, check that app's output, protected-content settings and exclusive audio mode. In **Wait for audio**, the first part of a sound can play before the Bluetooth channels are ready.

If only one side is audible, bring the other aid closer and check its charge. For persistent one-sided playback, stop media and reconnect the set. Report whether each aid connected and which side you heard.

## The app says Bluetooth or an aid is busy

Pause playback on other devices linked to the aids. If Windows reports an open device handle during the driver switch, close Bluetooth settings, Phone Link and apps actively using that Bluetooth radio. Retry once using built-in or wired controls. Keep the error if it recurs. Avoid forcing shared Windows services to stop.

## Bluetooth did not return after Stop

1. Pause Windows playback and choose **Stop**. If the dashboard cannot complete the request, choose **Exit** from the tray menu and allow the helper's watchdog to release the radio.
2. Open **Restore Bluetooth** from Start or run **Restore Bluetooth.cmd** from the app folder and follow the UAC prompt. The script checks that the original Windows Bluetooth driver starts again.
3. Open Windows Bluetooth settings and check that the adapter and its previously paired peripherals return. Check the default speaker volume and mute setting if sound is still missing.
4. If restoration fails, keep the error and leave **Remove hearing aid helper.cmd** until the original driver is working again. In Device Manager, check **Properties → Driver** for the supported Bluetooth function. Contact your PC maker for the original Bluetooth driver if it is no longer available on the system. Include the driver name, error and whether the radio is visible when reporting the problem.

## Collect a useful report

OpenASHA writes `build\exclusive\listener.log` and may retain the previous session as `listener.previous.log`. Copy the relevant lines once streaming has stopped. Share only a short, redacted excerpt and the steps to reproduce. Keep `.dpapi` records private. Refer to [Contributing](../CONTRIBUTING.md) for issue details and [Security](../SECURITY.md) for vulnerabilities.
