# Build OpenASHA from source

Building creates a Windows x64 MSI, a portable ZIP and SHA-256 files. The build does not install a service, switch the radio or start playback. Hardware is only needed for live tests.

## Build the public preview

For [0.2.7 preview 1](https://github.com/rhematt/OpenASHA/releases/tag/v0.2.7-preview.1), install the tools below and clone the tagged release in PowerShell.

~~~powershell
git clone --branch v0.2.7-preview.1 --single-branch https://github.com/rhematt/OpenASHA.git
Set-Location OpenASHA
~~~

For the previous dashboard, see the [0.2.3 build instructions](https://github.com/rhematt/OpenASHA/blob/v0.2.3-preview.1/docs/build.md).

## Build requirements

Install the following tools on Windows 11 x64.

| Tool | Requirement |
| --- | --- |
| Visual Studio | C++ x64 build tools, `vswhere` and Windows SDK 10.0.28000.0 |
| Rust | Stable `x86_64-pc-windows-msvc` toolchain with Cargo |
| Shell | Git and PowerShell 7 (`pwsh.exe`) on PATH |
| Frontend | Node.js 22 or newer with npm 10 or newer on PATH |
| App runtime | [WebView2 Evergreen Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) to open the dashboard |

From the root of this checkout, run the complete build. A direct Cargo build of the app relies on generated inputs.

~~~powershell
.\native\build.cmd
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
Get-ChildItem .\build\native\OpenASHA-Native-x64.*
~~~

The first build needs crates.io, npm and NuGet access. The [frontend preparation script](../native/fluent/prepare.ps1) downloads and verifies the [WebView2 SDK 1.0.3650.58](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3650.58), runs `npm ci` using the [lockfile](../native/fluent/package-lock.json) and produces a local HTML document. The native build embeds that document in the application. End users do not need Node.js or a development server.

## Inspect the result

1. In `build\native`, [verify the MSI and ZIP checksums](setup.md#verify-the-download). The ZIP should contain exactly `OpenASHA.exe`, `OpenASHA.Radio.exe`, `README.txt`, `LICENSE.txt` and `THIRD_PARTY.txt`.
2. Extract the ZIP to a new writable folder outside the checkout. Keep personal profiles out of the staging directory.
3. With all other copies closed, run `.\OpenASHA.exe --setup` from the extracted folder. Select **Help → Setup and recovery → Run checks**. A missing service is expected on a clean build machine.
4. Complete the [development checks](../native/DEVELOPMENT.md#verification) and [MSI preflight](../native/installer/README.md#release-checks) before sharing a package. MSI package codes and archive timestamps can differ across builds.

For the former Python and C# edition, use the [0.1.3 source tree](https://github.com/rhematt/OpenASHA/tree/v0.1.3).
