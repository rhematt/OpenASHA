# Build OpenASHA from source

Use the [native development guide](../native/DEVELOPMENT.md) for the toolchain, build outputs and verification checklist. Use a Windows 11 x64 machine, Git, Rust with the MSVC x64 target, Visual Studio C++ build tools, Windows SDK 10.0.28000.0 and PowerShell 7 on PATH.

~~~powershell
git clone https://github.com/rhematt/OpenASHA.git
Set-Location OpenASHA
git switch --detach v0.2.3-preview.1
.\native\build.cmd
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
Get-ChildItem .\build\native\OpenASHA-Native-x64.*
~~~

Omit the detached checkout when working on the current development branch. The command builds the native application, service executable, per-user MSI, portable ZIP and SHA-256 files. It does not install drivers, connect to hearing aids or start audio. The first build needs access to Cargo dependencies.

## Inspect a build

1. Confirm the MSI and ZIP checksums match their sidecars. Inspect the ZIP for exactly `OpenASHA.exe`, `OpenASHA.Radio.exe`, `README.txt`, `LICENSE.txt` and `THIRD_PARTY.txt`.
2. Copy the five files out of `build\native\package` to a new writable folder. Keep user profiles out of the source tree and packaging directory.
3. Start the copy with `--setup`. Use **Run checks** without starting playback. An absent service is expected on a clean build machine.
4. Follow the [installer checks](../native/installer/README.md#release-checks) and [hardware validation limits](../native/VALIDATION.md) before distributing an installer. A locally rebuilt MSI can have a different package code and archive timestamps.

The old Python, .NET and C++ build scripts belong to the [0.1.3 source tree](https://github.com/rhematt/OpenASHA/tree/v0.1.3). They are unnecessary for current builds.
