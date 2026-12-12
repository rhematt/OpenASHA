# Native preview validation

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

## Still to verify

Fresh service installation and recovery after a crash, MSI installation, repair and removal, enrollment of a new set, hardware volume buttons, automatic phone handoff, extended gaming sessions, sleep and resume, one-ear recovery over the air, and sign-in directly into Xbox mode all need separate physical trials. The preview still uses the radio exclusively.
