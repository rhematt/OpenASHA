# Native preview validation

## 0.2.7 preview 1 (unstable)

On Windows 11 x64, 46 isolated Rust checks passed. These covered direct startup with no saved remote, stale controls, delayed playback changes, Apple Media Service events and Generic Media Control Service (GMCS) states, opcodes and acknowledgements. The GMCS checks used synthetic values.

A headless renderer exercised 40 screen configurations with simulated state. Checks included narrow and wide windows, tray controls, full and unknown battery readings, keyboard input, pairing names and remote selection. An isolated Windows test then loaded the embedded page in the installed WebView2 runtime. It verified the Rust model reached a hidden dashboard and rendered the sample pair and battery controls.

The Windows x64 build from a clean export produced an MSI and a portable ZIP. All five MSI preflight actions passed on Windows build 26300. The five files in the embedded cabinet matched the portable ZIP and staging directory byte for byte.

These checks used no radio or audio hardware. Listening results below belong to earlier builds. This build still needs a live test of each remote protocol, a listening trial, a sign-in check and an interactive installer upgrade.

## 0.2.6 handoff preview 3 (private)

On Windows 11 x64 with two Oticon Real 1 aids, the direct listener started with phone audio paused. The dashboard reported 562 frames per ear, no missed credits, one dropped capture block, no capture gaps or underruns, a 22 ms longest send gap and 78 ms for ASHA Start. This measures host delivery, not acoustic latency.

With the Windows video playing, the listener heard iPhone audio about one second after pressing Play on the phone. The app recorded link cleanup below 1 ms, a confirmed Windows Pause in 70 ms and Bluetooth restoration in 2,079 ms. Pause and restoration ran concurrently. The app cannot timestamp the tap on the iPhone or the onset of sound. This was a single trial. The iPhone displayed “Bluetooth connected” in an earlier test. No accessory name or originating process was established.

The application and guide were updated in place. The system helper, pairing records and sign-in configuration were unchanged. The MSI and ZIP passed file and checksum checks. Installation and upgrade of this private MSI were not exercised.

## 0.2.5 handoff preview 2 (private)

The earlier preview could stop at a saved iPhone timeout before asking the hearing aids for a channel. The Windows device record matched the saved Apple Media Service. Windows listed the service as present, but the playback request timed out twice. A presence record is insufficient evidence of a live connection.

With remote control off, the listener now bypasses Apple Media Service entirely. Thirty-one offline checks passed, including the direct connection decision with and without a saved phone. The MSI and ZIP each contained five files matching the staging hashes. The installed application and guide were updated separately, using the existing helper and pairings. The dashboard reached **Waiting for Windows audio** on automatic launch.

With iPhone media playing through the aids, a direct Windows attempt returned the error mapped to [LE credit-based connection response 0x0004](https://www.bluetooth.com/wp-content/uploads/Files/Specification/HTML/Core-61/out/en/host/logical-link-control-and-adaptation-protocol-specification.html). The aid had no channel resources available before Media Start. Phone audio continued. With the iPhone still paired but paused, the listener confirmed Windows audio in both ears. Starting playback on the phone took the aids back and the Windows player paused. This does not establish an MFi handoff protocol or prove that all resource refusals have the same cause.

## 0.2.4 handoff preview 1 (private)

The Windows x64 build passed 30 offline checks, including 128 hidden-window layouts. An isolated test build exercised the same Rust priority decisions and message exchange using synthetic notification sequences. Cases included an already-playing Windows session, Play during Bluetooth restoration, an ongoing game, a short alert, a delayed Pause acknowledgement, a missing acknowledgement and renewed iPhone playback. The tests did not connect to real devices.

The planned Apple Media Service trial for this build covered startup during phone playback, a Windows Play request, a return to the phone and another Windows Play request during radio recovery. These were test scenarios. No live result was recorded for this build.

## 0.2.3 preview 1

On a Windows 11 x64 handheld with the supported MediaTek adapter and two Oticon Real 1 aids, the development builds completed these checks.

- After an interrupted shutdown, the adapter remained bound to WinUSB. Updating the idle service preserved its binding and previous executable. The recovery-only path restored the original Windows driver and cleared the temporary interface registration.
- The listener reached both aids after checking the saved Apple Media Service. Both battery readings appeared. Switching to the phone released the radio and restored Windows Bluetooth.
- The restored and maximized dashboard displayed distinct battery labels and a single volume percentage. Hidden window tests covered 64 combinations of layout, state and display scale.
- Isolated tests exercised early shutdown, stale bindings, service races, failed recovery, phone retry and cancellation.

Release checks compared all five staged files against the embedded MSI cabinet and portable ZIP by SHA-256. Both versions matched. The MSI has a new product code, the existing upgrade code and the Signature table. Ten offline checks passed, including 128 hidden window layout cases. A resource check distinguished the packaged helper and an installed recovery-capable helper from an older image.

The hardware checks used development builds. The packaged MSI upgrade, repair and removal, the in-app helper upgrade prompt, a full reboot during playback and automatic return from the phone in Xbox mode still need independent verification.

## Installation and migration in 0.2.2

On 12 December 2026, the 0.2.1 MSI failed with return code 1603 and error 2228 during AppSearch. The package omitted the Signature table. Version 0.2.2 adds the empty table required for a registry-only search. In a Windows Installer session, AppSearch found Windows build 26300. LaunchConditions, CostInitialize, FileCost and CostFinalize all completed successfully.

The per-user 0.2.2 MSI installed in passive mode. All five installed files matched the release staging folder. Windows Installer successfully removed the old 0.1.1 registration, which had contained updated 0.1.3 app files. The original radio service was retained. The earlier Python environment was removed after verifying both protected hearing-aid records, the saved name, phone record and preferences. This migration used a local procedure. The public **Copy saved pairs** command does not transfer startup or phone permissions.

The installed dashboard showed the saved pair at 30%. The app saved **Dashboard** and **Connect on startup**. Windows initially deferred startup until desktop entry. After selecting **Start at log in**, the choice persisted when Windows Settings was closed and reopened. There was no reboot, sign-out, new pairing, radio switch or audio playback during this installation check.

## Physical trial on 12 December 2026

One Windows 11 x64 handheld, a built-in MediaTek MT7922 USB Bluetooth function and a binaural set of Oticon Real 1 hearing aids were used. The earlier service was already installed. The app ran from an isolated folder. Startup, phone control preferences and the original protected records were left unchanged.

1. The app passed the silent Windows audio and radio service checks. Copy saved pairs transferred the existing encrypted records. Two native sessions connected without enrollment. Each ear reported 40% battery during the check.
2. The first 400 ms tone at 30% was **not heard**. ASHA Start and the dashboard status were insufficient evidence. Subsequent changes reset the packet deadline after Start, drained capture events more often and added per-ear delivery measurements. The next sound was longer, so the trial cannot isolate the cause of the first result.
3. A Windows application played a four-second melody through the normal audio path. The listener confirmed **both ears** at 30%. After playback the app returned to connected idle. Stop completed and the original Windows BTHUSB binding was independently confirmed active.

| Observation | Left | Right |
| --- | ---: | ---: |
| Frames submitted at the first reading | 596 | 596 |
| Nonzero frames at that reading | 567 | 567 |
| Frames submitted at the end of the session | 1,021 | 1,021 |
| Nonzero frames at the end | 965 | 965 |
| Unavailable credits at send time | 0 | 0 |
| Maximum PCM magnitude after the gain stage | 300 | 300 |

The first reading showed 119 ms for the Start handshake and a longest interval of 22 ms between submissions. The final reading showed a later 58 ms Start, a 22 ms maximum interval, zero capture discontinuities, zero underruns and one discarded capture block. These are host-side observations for the Windows mix, including silence and other sounds. The two readings describe the same session at different times. They cannot establish end-to-end latency, packet reception at the aids or the duration of a specific sound.

## Isolated engineering checks

- Compared 10,000 synthetic audio frames and the Start, Stop and volume commands with the previous host at the controller boundary. Bytes matched.
- Exercised credit starvation, malformed messages, authentication failures, side and identity checks, one-ear recovery and bilateral release using a scripted controller.
- Verified interoperability of synthetic protected records in both directions. Tested profile selection, incomplete sets, name validation, preference persistence and removal in a disposable folder.
- Decoded generated G.722 through an independent decoder across the full volume range. Checked stereo separation, mono downmix, silence, mute, resampling and predictor reset. Simulated speaker guard, queue and restoration failures.
- Inspected real Win32 controls on the handheld. Verified text and checkbox roles, review before scanning, importing, renaming a disposable profile and an idle exit.
- Checked the MSI database, wizard links, tab cycles, default actions, package identity, cabinet and file list. Compared the portable archive and checksums against staged files. No real pairing material or private test fixtures belong in either package.

## Desktop checks in 0.2.1

With playback disconnected, Windows 11 accepted the notification icon, taskbar overlay and three thumbnail buttons. The six native menus exposed accessible names. The Settings and Playback shortcuts, quick controls, keyboard context menu, dark menu bar, maximize and restore controls and single-instance recovery after hiding were exercised on the handheld. Initial tests used an empty profile. The packaged app reopened the existing saved pair and displayed its quick controls at 30%. The pairing files were unchanged. The earlier bilateral audio result applies to the 0.2.0 listening trial.

A calculation sampled 4,096 RGB accent colours in each theme, stepping each channel by 17. The lowest contrast ratio across the primary button text and selected sign-in text was 4.54 to 1 or better. This checks the colour calculation. The device was inspected in dark mode. The packaged MSI and ZIP matched their checksums and contained the same five files. The MSI shortcut property matched the process application ID.

Still to check on a desktop session are direct clicks inside Explorer's hidden icons and thumbnail toolbar, live status changes during streaming, Explorer restart and high-contrast mode.

## Still to verify

Fresh service installation and crash recovery, the full interactive MSI wizard, native repair and uninstall, enrollment of a new set, hardware volume buttons, automatic phone handoff, extended gaming sessions, sleep and resume, one-ear recovery over the air and sign-in directly into Xbox mode all need separate physical trials. The preview still uses the radio exclusively.
