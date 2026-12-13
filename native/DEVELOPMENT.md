# Developing OpenASHA Native

The app runs as the signed-in user on Windows 11 x64. The dashboard and quick controls use Fluent UI React in WebView2. Rust owns playback, device records and source switching. The service manages a temporary driver change for one supported Bluetooth adapter. No custom kernel driver or test signing is required.

## Build

Follow the [toolchain instructions](../docs/build.md#build-requirements). From the root of the checkout, run the build in PowerShell.

~~~powershell
.\native\build.cmd
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
~~~

[build.cmd](build.cmd) selects the x64 Visual Studio environment using `vswhere` and builds the C service and client library. [compile.ps1](compile.ps1) prepares the local dashboard, builds the Rust application with locked dependencies and runs [package.ps1](package.ps1). The package includes the C shell, C++ WebView2 host and static WebView2 loader in the main executable.

| Output under `build\native` | Purpose |
| --- | --- |
| `fluent.html` | Generated local dashboard document embedded in the application |
| `fluent-notices.txt` | Licence inputs for the bundled JavaScript |
| `package\OpenASHA.exe` | Dashboard, tray controls, playback worker and speaker guard |
| `package\OpenASHA.Radio.exe` | Service installation, maintenance and radio switching |
| `OpenASHA-Native-x64.msi` | Per-user installer |
| `OpenASHA-Native-x64.zip` | Portable distribution of the same five files |
| `*.sha256` | File integrity checksums |

Copy the five staged package files to a new writable directory before testing. Launching in `build\native\package` can place personal records in the staging directory. Packaging rejects extra files and folders. The build remaps source paths. Package codes and archive timestamps can vary.

## Dashboard

[prepare.ps1](fluent/prepare.ps1) verifies the NuGet SDK digest and uses `npm ci --ignore-scripts`. [build.mjs](fluent/build.mjs) bundles [Fluent UI React](https://fluent2.microsoft.design/get-started/develop), CSS and application code into a document up to 2,000,000 bytes long. It computes a content security policy hash for the inline script and collects licences from the packages that contribute to the bundle. Keep [package.json](fluent/package.json), [package-lock.json](fluent/package-lock.json) and the [notices](../THIRD_PARTY_NOTICES.md) in sync.

The [WebView2 host](app/fluent.cpp) creates a [dashboard and quick panel](fluent/main.jsx). The renderer receives display state from [ui.rs](app/src/ui.rs) and sends bounded action messages to the host. The [Rust app](app/src/main.rs) applies those actions. Keep protected records out of serialized state. Treat device names as untrusted text. Avoid remote content, host objects and direct service access from the renderer.

[shell.c](app/shell.c) manages the Windows message loop and native windows. Keep [menu resources](app/app.rc), [commands](app/commands.h), Rust actions, React controls and [Explorer integration](app/desktop.h) consistent. The dashboard must be ready to accept Stop before automatic connection begins.

## Audio and Bluetooth

- [Profile storage](app/src/store.rs) uses the existing protected record format. Import copies complete pairs without overwriting existing matches or granting permission to control a remote.
- The [worker](app/src/worker.rs) coordinates capture, acquisition, the 20 ms audio loop, one-ear recovery, release and restoration. Keep the service heartbeat independent of transport waits.
- [Source switching](app/src/handoff.rs) separates sign-in, Connect, Windows media playback and sustained app sound. The Windows player watcher uses [system media sessions](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager). Loss of both links can trigger release. It cannot identify another source.
- [Media control](app/src/phone.rs) accepts one approved Windows Bluetooth device. It uses [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) or the experimental [GMCS client](app/src/gmcs.rs). The selected identity is protected with current-user DPAPI. Remote access requires Windows Bluetooth before the worker takes the adapter.
- Direct playback bypasses both remote services. The [ASHA control point](https://source.android.com/docs/core/connect/bluetooth/asha) sends Start after channel setup. An L2CAP refusal occurs before Start. Battery data conveys no routing information. MFi Audio Handoff would require separate evidence of a supported host interface and access to the applicable [MFi specifications](https://mfi.apple.com/en/how-it-works.html).

See the [architecture](../docs/architecture.md), [transport](transport/README.md), [audio engine](audio/README.md), [service](service/README.md) and [installer](installer/README.md) for component details.

## Interaction conventions

Keep Ctrl+1, Ctrl+2 and Ctrl+3 mapped to Playback, Hearing aids and Settings. Expose status in words and colour. An unknown battery reading should display a dash. Keep one primary action per step and provide keyboard equivalents for touch actions. Separate destructive actions from selection and show the chosen name in confirmations. Enrollment, deleting records, enabling remote control and service installation require explicit user actions.

## Verification

### Without a radio switch

1. Launch a copy in an empty writable folder with `--setup`. Check a second launch, opening and dismissing **Add hearing aids**, and the empty profile. Window activation must not trigger a scan or playback.
2. Check light, dark and high contrast themes, scaling, touch, Tab order, keyboard shortcuts, screen-reader names and focus after navigation. Verify tray, quick controls and taskbar commands. Use a disposable Windows account for sign-in tests.
3. Exercise direct mode with and without a saved remote. Include a short alert, a continuing game and a fresh Windows Play event. For simulated remote tests, cover unsupported Pause, timeouts, missing confirmation and renewed remote playback. Never send a Play command as a fallback.
4. Run **Help → Setup and recovery → Run checks**. Stop here unless the listener has agreed to interrupt Bluetooth.
5. Run the [MSI preflight](installer/README.md#release-checks). Inspect the database, cabinet and ZIP contents. Compare every file with staging and verify the checksums. Exercise installation, repair and removal separately in an isolated Windows environment.

### With the listener's agreement

Keep a wired or built-in control available. Pause private media. Pairing a new set and playing audio each need the listener's agreement.

1. Connect a saved set and inspect both battery readings and signal levels. Start familiar media at low volume. Check each ear with the listener and record the delivery counters in **View → Device details** separately.
2. Pause playback for eight seconds and check that the stream stops. Resume and verify both channels. Test **Release audio**, **Resume on PC** and **Stop** separately. Confirm that Stop restores the original radio driver and speaker mute state.
3. For source switching, record the mode, which player started first, whether the previous source paused and when the listener heard the new sound. Keep host timing and reported listening delay separate. Test each remote service independently.
4. Record long playback, sign-in, one-ear recovery and interrupted-session restoration as separate trials. List untested paths in the [validation record](VALIDATION.md).

Keep keys, pairing records, addresses, raw traces and private media out of issues and pull requests. Follow the [security policy](../SECURITY.md).
