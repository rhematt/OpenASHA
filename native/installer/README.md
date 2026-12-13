# Native Windows Installer package

This directory builds the Windows 11 x64 per-user preview installer. Its C authoring tool uses the Windows Installer database API and the inbox Cabinet Maker. The build requires the same Visual C++ and Windows SDK environment as the [radio broker](../service/README.md). There is no runtime installer framework.

## Build inputs

Stage only the release files below in `build\native\package`. The cabinet allowlist is defined in [database.c](database.c).

| File | Source |
| --- | --- |
| OpenASHA.exe | Release build of the Rust application |
| OpenASHA.Radio.exe | Native service and maintenance tool |
| LICENSE.txt | Project MIT license in ASCII |
| THIRD_PARTY.txt | Notices and licenses for the contents of this build |
| README.txt | Installation, usage, limitations and recovery guidance |

Run the following from the repository root.

~~~powershell
.\native\installer\package.cmd
~~~

The result is `build\native\OpenASHA-Native-x64.msi`. The wizard includes installation, repair, removal, cancellation and completion pages. The MSI does not start the application, copy existing pairing records, start a service or modify Bluetooth. It contains no custom actions. Windows Installer applies standard actions to the current user's files, Start menu shortcut and registry markers.

## Preview isolation

The 0.2.x packages share an UpgradeCode, the **OpenASHA Native** shortcut and the default installation directory `%LOCALAPPDATA%\Programs\OpenASHA Native`. A newer native MSI upgrades the previous native installation. The 0.1.x app has its own identity and stays installed during [migration](../../docs/setup.md#move-from-01x). Both editions use the same physical adapter and radio service. Stop one listener before connecting from the other.

The Fluent dashboard needs the [WebView2 Evergreen Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). The MSI does not install the runtime or the privileged radio helper. Approve **Set up helper** separately in the app.

Turn off startup in the preview, stop playback and exit before uninstalling. A user-managed sign-in shortcut is outside the MSI's ownership. The package preserves saved sets and the shared helper. See [maintenance and recovery](../service/README.md#maintenance-and-recovery).

## Release checks

The Windows build check reads CurrentBuildNumber through a 64-bit RegLocator entry. [AppSearch requires the Signature table](https://learn.microsoft.com/en-us/windows/win32/msi/appsearch-action) even when a registry search returns a raw value. The table must exist and contain no file signature for WinBuild. Older packages without this table can fail with error 2228 and an overall 1603 result.

From the repository root, validate the search and costing actions without running the install sequence.

~~~powershell
$installer = New-Object -ComObject WindowsInstaller.Installer
$path = (Resolve-Path .\build\native\OpenASHA-Native-x64.msi).Path
$session = $installer.OpenPackage($path, 1)
foreach ($action in 'AppSearch','LaunchConditions','CostInitialize','FileCost','CostFinalize') {
    if ($session.DoAction($action) -ne 1) { throw "Failed action $action" }
}
if ([int]$session.Property('OA_BUILD') -lt 22000) { throw 'Missing Windows 11 build number' }
~~~

This does not exercise file installation. The [validation record](../VALIDATION.md) describes the separate passive installation check.

The generator checks the input files and version resources. Update both executable resources and the installer version together. Assign a new ProductCode on a version change while retaining the preview UpgradeCode. Every package receives a new PackageCode. Do not distribute divergent builds under the same version.

Inspect the generated database, check that the embedded cabinet matches the staged binaries and notices, and exercise interactive installation, repair and removal on an isolated test machine before treating a build as a tested installer. Successful package creation alone does not exercise those flows.
