# Compatibility

| Component | Preview scope |
| --- | --- |
| Windows | Windows 11 x64 in the signed-in desktop session. Physical playback was verified on Windows 11 Home 26H2. |
| Bluetooth controller | One supported MediaTek MT7922 Bluetooth USB function with hardware ID `USB\VID_0489&PID_E0F5&MI_00`. Setup also checks the original OEM package and Microsoft's inbox WinUSB package. |
| Hearing aids | A left/right set implementing binaural ASHA, encrypted links and G.722 stereo playback. Oticon Real 1 is the physically verified model. |
| Playback source | Capturable Windows application audio. Use the built-in Windows speakers as the default endpoint. OpenASHA manages speaker mute during a session. |
| Microphone | The existing Windows microphone remains available to apps. ASHA has no audio return path from the hearing aids. |
| Other Bluetooth accessories | Devices on the selected radio pause while OpenASHA controls it. They can reconnect after Windows reclaims the radio. |
| Other hearing-aid transports | MFi and Bluetooth LE Audio are separate protocols. An aid must support ASHA for this app to stream audio to it. |

Open **Device Manager → Bluetooth**. Select the USB Bluetooth adapter and choose **Properties → Details → Hardware Ids**. If the expected ID is absent or setup reports no unique compatible adapter, stop there. An MT7922 model name alone does not establish that the USB function and its installed driver are supported. If you want to request another adapter, report its hardware ID and OEM driver version without posting the full device instance path.

Confirm ASHA support in your hearing-aid manual or manufacturer compatibility information. Bluetooth pairing in Windows only shows that Windows recognizes a device. The set also needs two valid ASHA sides, an audio channel and the timing and framing needed for stereo streaming. [Android ASHA specification](https://source.android.com/docs/core/connect/bluetooth/asha) · [Oticon Real product information](https://www.oticon.com/products/hearing-aids/family/real).

Core streaming and reconnection have been verified through the original desktop build on the supported hardware. Public archives can be built and inspected offline. A new combination of PC, controller driver, hearing-aid firmware or application audio routing still needs a local check. Gameplay in Xbox mode has not been independently verified for this release.
