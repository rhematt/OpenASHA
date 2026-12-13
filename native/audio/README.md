# Windows audio and ASHA payloads

This crate is the audio path for OpenASHA on Windows 11 x64. Rust owns the stream lifetime, resampling, volume control and packet boundaries. C handles Core Audio, speaker protection and G.722 encoding. There is no Python, .NET or external codec runtime in this component.

## Building

Use the Rust MSVC toolchain and Visual Studio C tools with a Windows SDK that provides `audioclientactivationparams.h`. The release target is `x86_64-pc-windows-msvc`. From the repository root, run the following command to check the library independently.

```powershell
cargo build --locked --release --manifest-path native/audio/Cargo.toml --target-dir build/audio
```

The app's Cargo lockfile determines versions for the integrated build. The `cc` build dependency compiles the C17 sources. The executable links Windows system libraries including MMDevAPI, Ole32 and User32.

## Integration

- Dispatch `--audio-guard` to `asha_audio::guard_main()` before handling window or single-instance logic. This mode accepts an anonymous-pipe handshake from the parent.
- Call `asha_audio::probe()` on a worker thread in the multithreaded COM apartment. It verifies the default speaker form factor and starts and stops process-tree loopback without reading samples or changing speaker settings.
- Create `Audio::open(initial_level)` on the worker thread. This begins speaker protection immediately, including when waiting for Windows audio. Opening caps the initial hearing-aid level at 30%.
- Poll on the owning worker every few milliseconds. Apply `LEVEL n` notifications to the app slider. Each returned frame contains two 160-byte G.722 payloads, two relative display meters, source activity and signed ASHA attenuation. The transport sends the common sequence number, controls credits and applies attenuation changes.
- Wait for the first audible frame before ASHA Start. An idle placeholder with `audible == false` before Start has no valid payload. Once streaming, send subsequent silent frames until Stop. Call `reset_encoder()` at each new stream, including rejoining a second aid. `set_mono(true)` uses the stereo average for single-aid recovery.
- `muted_player()` checks whether a muted audio session has a measurable signal. This instantaneous hint can miss intermittent sounds. It collects no application names or process identifiers.
- Drop `Audio` to release the guard. Pause media first because Windows playback can return to the speakers.

## Timing

The worker and the separate guard each request the Windows MMCSS Audio task for their active scope. If Windows declines, they keep normal scheduling. On the streaming worker, call `wait_for_frame()` when polling returns no frame. A high-resolution waitable timer or the capture event wakes it within the requested interval, capped at 4 ms so the radio also gets serviced. The fallback waits on the event with a millisecond timeout. Capture and radio access stay on the owning thread. Synchronous signal-strength reads run while connected and idle.

After ASHA Start, rebase the cadence with `after_start()`. Call `verify_output()` immediately before transmission, and `sent()` with the completion time. The nominal period is 20 ms. The next deadline stays at least 16 ms after the previous send. Late wakes skip elapsed deadlines instead of bursting packets.

The OAG2 handshake and nine-byte replies are private to the two processes in the same executable. Each reply contains a status or volume byte and a little-endian 64-bit Windows tick count. Only the initial ready reply and verified mute heartbeats count as protection. After one second without fresh proof, the parent must independently verify the original default endpoint and mute within 80 ms. It repeats that check at least every 80 ms while sending. A failed check, lost child, invalid record or three seconds without a guard confirmation stops the session. A parent check cannot extend the three-second deadline.

## Signal path

Process loopback excludes the current process tree. The client requests 48 kHz stereo PCM16 and retains three complete 20 ms blocks plus a partial block. A 145-tap Blackman-windowed low-pass FIR decimates by three, with 1.5 ms group delay. Independent G.722 predictor states encode 320 samples per side at 64 kbit/s. A source peak of eight PCM counts marks activity. Underruns supply silence.

The linked peak limiter and ASHA gain follow the original listener curve. Lower settings apply immediately. Increases advance one percentage point every five frames, slowing to ten frames at 70%. At 30% the PCM bound is 300 and ASHA attenuation is −12 dB. At 100% the limiter passes the resampled signal at unity. The meters describe digital levels. Acoustic loudness depends on the hearing aids.

## Windows volume and recovery

The guard uses a silent, nonpersistent OpenASHA audio session on the default multimedia output. The output must report the Windows **Speakers** form factor. The form factor alone cannot distinguish built-in speakers from all external devices. The guard verifies the same endpoint before muting, checks it while active, listens for volume media keys and mirrors changes between Windows and the app. Other applications' sliders remain untouched. The default endpoint continues to display muted during listening. This approach does not register a new sound output or capture a microphone.

The parent and guard retain independent snapshots of the original output. Pipe closure tells the guard to restore the prior level before releasing mute. The parent attempts recovery if the guard crashes. A device reset, removal or simultaneous termination of both processes can prevent restoration. Check the selected Windows output, level and mute before resuming playback after any such failure.

## Source and licenses

OpenASHA's original code is MIT licensed. The encoder and required headers in [vendor/libg722](vendor/libg722) come from [sippy/libg722 at a2688d2](https://github.com/sippy/libg722/tree/a2688d2123d36f2d4392a1a92e1a8132a3eaceda). This copy strips trailing whitespace and replaces a potentially negative signed left shift in the bounded predictor with multiplication by four. The CMU, Steve Underwood and Sippy Software notices are preserved in [the upstream license](vendor/libg722/LICENSE). Include this file with source and binary redistributions.

See the [Windows application loopback sample](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/) and [ASHA specification](https://source.android.com/docs/core/connect/bluetooth/asha) for the respective interfaces.
