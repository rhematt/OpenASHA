# Compatibility and limits

| Component | Current scope |
| --- | --- |
| Windows | Windows 11 x64. The preview targets the MSVC x64 ABI. ARM64 has no tested package. |
| Radio | One MediaTek MT7922 USB function matching `USB\VID_0489&PID_E0F5&MI_00`. Both the original OEM driver and inbox WinUSB candidate must be available. Matching the marketing name alone is insufficient. |
| Hearing aids | A binaural ASHA pair supporting encrypted LE connections, 20 ms timing and 16 kHz G.722. Saved Oticon Real 1 pairings were used for the listening trial. Other models remain unverified. |
| Audio | Application audio permitted by Windows process loopback. The default multimedia output must be built-in speakers. Protected or exclusively routed streams may not be captured. |
| Other Bluetooth devices | Devices using the same radio disconnect for the duration of the lease. Use built-in controls, wired devices or a mouse with its own receiver. |
| Phone | Optional Apple Media Service playback control for a selected paired iPhone. Pause requires Windows Bluetooth availability. This is separate from MFi audio, call handling and automatic Apple device handoff. |
| Xbox | Windows 11 Xbox mode only. There is no retail Xbox console package. |

## Check your computer

In Device Manager, find the Bluetooth adapter, open **Properties → Details → Hardware Ids** and compare the USB function ID with the table. Do not change the driver. In OpenASHA choose **Help → Setup and recovery → Run checks**. Stop if a check reports unsupported hardware or ambiguous adapters.

ASHA carries audio from the PC to the hearing aids. Use the microphone selected in Windows for voice chat. Bluetooth LE Audio, MFi and ASHA are separate capabilities. A Bluetooth pairing or a visible battery service alone does not prove compatibility.

See the [validation record](../native/VALIDATION.md) for physical evidence and outstanding tests. [Troubleshooting](troubleshooting.md) covers recovery without deleting a pairing.
