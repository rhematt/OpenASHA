# Contributing

## Report a problem

Search existing issues on [GitHub](https://github.com/rhematt/OpenASHA/issues) first. For a new issue, include the OpenASHA version, Windows version and architecture, Bluetooth controller model and hardware ID, hearing-aid model and steps to reproduce. Describe the expected result, what happened and whether Windows Bluetooth returned after **Stop**. Say whether the result came from a physical device or a simulation.

Review log excerpts before posting. Remove full Bluetooth addresses, aid names, device instance paths, Windows user paths and other personal details. Keep all `.dpapi` files private. Use [private vulnerability reporting](SECURITY.md) for security defects.

## Propose a change

1. Open an issue for changes to supported hardware, audio routing, pairing, driver switching or the privileged service. Include the hardware and Windows versions you can verify.
2. Build from a clean checkout using the [build guide](docs/build.md).
3. Keep the change focused. Document the user-visible behavior and include verification steps and results in the pull request.
4. Check failure paths and restoration after any change to Bluetooth ownership. Check both aids and the left/right channel mapping after a playback change.
5. Send a pull request against `main`. Leave test programs, local traces, pairing records and build artifacts out of commits. Include short reproduction steps or a link to a separate repro in the pull request when useful.

The project uses native Windows APIs in its C++ helpers, WPF for the dashboard and Python for Bluetooth and stream processing. Use each file's existing conventions. Keep privilege confined to radio binding changes and follow the fixed operation set in the [architecture](docs/architecture.md).

By contributing, you agree to license your changes under the project's [MIT License](LICENSE). Keep attribution and identify the source and license of any third-party material.
