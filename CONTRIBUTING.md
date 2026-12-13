# Contributing to OpenASHA

OpenASHA currently targets Windows 11 x64, one verified USB Bluetooth function and stereo ASHA playback. Start with the [architecture](docs/architecture.md), [compatibility limits](docs/compatibility.md) and [validation record](native/VALIDATION.md).

## Report a problem

Search [existing issues](https://github.com/rhematt/OpenASHA/issues). Include the exact release and packaging format, Windows build, radio and hearing-aid models, what you did and what happened after Stop. State whether Windows Bluetooth and the original speaker mute state returned. For an installer failure, include the first relevant action and error code. For a source switch, identify direct playback, Apple Media Service or Generic Media Control Service. Include which player started first and whether the other paused.

Keep pairing files, names, addresses, private audio, raw captures and unredacted logs out of public reports. Report security issues [privately](SECURITY.md).

## Make a change

1. Branch from `main`. Keep the change focused and explain the user-visible problem.
2. Follow the [build guide](docs/build.md). Keep the Cargo and npm lockfiles in sync with their manifests. Update [licence notices](THIRD_PARTY_NOTICES.md) and package generation for dependency changes.
3. Use Rust formatting and follow the surrounding C, C++ and React styles. Keep Windows UI work on the UI thread. Keep radio operations and audio deadlines off that thread. Do not block the service heartbeat during scanning, connection or silence.
4. Run the [relevant checks](native/DEVELOPMENT.md#verification). Describe the environment, exact commands, results and anything untested. A successful software simulation or frame counter cannot establish that a listener heard both channels.
5. Update affected documentation and the [changelog](CHANGELOG.md). Submit a pull request with a short summary, validation evidence and a rollback plan for installer or radio changes.

Use an empty profile for development. Do not include generated packages, local test harnesses, machine-specific paths or personal records in a pull request. Do not claim hardware compatibility solely from a matching chip family. Keep the existing adapter allowlist narrow until the original driver can be restored safely on the proposed hardware.

## Hardware testing

Get the listener's agreement before a radio interruption, pairing or playback. Use built-in controls or a wired input device. Begin at low volume. Pause media before stopping. Verify per-ear sound, speaker restoration, radio restoration and reconnection separately. For UI changes, check keyboard and touchscreen operation, controller access, display scaling, system contrast and screen-reader names. Test with a synthetic profile. Use only local assets and keep Bluetooth secrets out of the renderer.

By contributing, you agree to license your original contributions under the [MIT licence](LICENSE). Keep attribution for third-party code and assets.
