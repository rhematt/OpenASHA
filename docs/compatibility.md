# Compatibility and limits

The [hardware trials](../native/VALIDATION.md) used a Windows 11 x64 handheld, a MediaTek MT7922 USB Bluetooth function and a saved pair of Oticon Real 1 hearing aids. Further models and fresh enrollment need independent testing.

## Check your computer

1. In Device Manager, open the Bluetooth adapter's **Properties → Details → Hardware Ids**. Look for `USB\VID_0489&PID_E0F5&MI_00`. A matching chip name alone is insufficient. Leave the original driver installed.
2. Keep a touchscreen, wired input or separate receiver available. OpenASHA disconnects other Bluetooth devices on this radio while scanning, pairing or listening.
3. Choose **Help → Setup and recovery → Run checks**. Stop if the app reports unsupported hardware or ambiguous adapters.

| Component | Requirement |
| --- | --- |
| Windows | Windows 11 x64. The Fluent dashboard also requires the [WebView2 Evergreen Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). ARM64 has no tested package. |
| Radio drivers | The supported function must have its original OEM driver and the Windows WinUSB driver available. |
| Hearing aids | Matching left and right ASHA aids with encrypted Bluetooth LE links, 20 ms timing and G.722 at 16 kHz. |
| Audio | Keep built-in speakers as the default multimedia output. Protected audio or exclusive playback can be unavailable to Windows process loopback. |
| Voice chat | Select a separate microphone in Windows. ASHA carries playback only. |
| Xbox mode | Supported as a [Windows startup option](setup.md#xbox-mode-startup) on a handheld. Retail Xbox consoles cannot run this package. |

## Which hearing aids can connect?

Look for ASHA in the manufacturer's compatibility information. MFi and Bluetooth LE Audio are separate protocols. A Bluetooth pairing or battery reading alone cannot establish ASHA compatibility.

The [transport](../native/transport/README.md) checks each aid's side, full pair identifier and codec. Each ear needs an LE L2CAP credit-based channel with an MTU and MPS of at least 167 bytes, at least eight initial credits and a link transmit length of at least 167 bytes. New pairing uses LE Secure Connections Just Works. Passkeys, out-of-band pairing and new legacy pairings are unsupported.

## Can I keep using my phone?

Yes, you can keep the phone paired to the hearing aids. Pause its audio before connecting the PC. Direct playback needs no phone-to-PC pairing. Device firmware determines whether another source can take the aids back.

The earlier v0.2.3 preview offers **iPhone priority**. The 0.2.7 preview adds [Audio sources](../native/README.md#audio-sources) with optional Pause for one paired device exposing Apple Media Service or Generic Media Control Service. GMCS support is experimental. Availability depends on the remote player, permissions and the services Windows can reach. There is no automatic call routing or MFi handoff.

See [Troubleshooting](troubleshooting.md) for recovery without deleting pairings.
