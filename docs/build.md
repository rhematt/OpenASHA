# Build OpenASHA

Build from a clean source checkout on Windows x64. The build creates the dashboard, helper executables and Windows release archive without configuring Bluetooth.

## Toolchain

- Visual Studio or Visual Studio Build Tools with **Desktop development with C++**, the x64 MSVC toolset and Windows SDK access. [Microsoft C++ command-line build tools](https://learn.microsoft.com/en-us/cpp/build/building-on-the-command-line).
- Windows SDK **10.0.28000.0**. The build uses its native headers, libraries and WinRT metadata. [Windows SDK](https://learn.microsoft.com/en-us/windows/apps/windows-sdk/).
- .NET Framework **4.8.1 Developer Pack** for the WPF dashboard and WinRT reference facades. [Developer Pack](https://dotnet.microsoft.com/en-us/download/dotnet-framework/net481).
- 64-bit Python **3.11**, available through the Windows Python launcher or `python.exe` on `PATH`. The build uses Python's standard library to create the ZIP. The packaged setup uses the same interpreter with pip. [Python on Windows](https://docs.python.org/3/using/windows.html).

## Build and package

From the repository root in PowerShell, build the portable ZIP and MSI.

```powershell
.\tools\build-release.cmd
```

The build writes `OpenASHA-Windows-x64.zip`, `OpenASHA-Windows-x64.msi` and a `.sha256` checksum for each under `build\release`. Keep the ZIP's folder structure together when opening or distributing the portable build. Verify the SHA-256 after copying or downloading either package.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\build\release\OpenASHA-Windows-x64.zip
Get-FileHash -Algorithm SHA256 -LiteralPath .\build\release\OpenASHA-Windows-x64.msi
```

The archive carries the app, the native Windows tools and the Python sources it needs. It obtains its Python dependencies during setup from `tools/requirements-win-x64.txt`. Review the [third-party notices](../THIRD_PARTY_NOTICES.md) before changing dependency source, version or distribution.

The release build invokes `tools\build-msi.py` after packaging the ZIP. The MSI uses native Windows Installer dialogs for a per-user install. The optional launch action on the final page opens the installed dashboard in the user's session. The dashboard handles dependency setup and requests separate administrator approval for the radio helper.

Open the package on a compatible PC and follow [installation and first use](setup.md). From the extracted package root, `.\build\live-audio.exe --probe` checks the loopback audio client. `.\build\speaker-level.exe --check` checks the default audio endpoint. `.\build\exclusive-radio.exe detect` reports whether the expected radio and driver packages can be identified without changing their state. The last command can print a device instance path. Redact it from public reports.

## Preparing a release

Build from the commit you plan to tag. Check the packages for the executable, helper, setup and recovery scripts, pinned dependency lockfile and licenses. Smoke-test both install paths before pairing any aids. Report the OS version, controller and aid models for hardware checks. Include both packages and their SHA-256 files with the tag. Keep user data, old logs, protected bonds and diagnostic programs out of published artifacts.
