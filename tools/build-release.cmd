@echo off
setlocal
pushd "%~dp0.." || exit /b 1
set "vswhere=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%vswhere%" goto prerequisites
for /f "usebackq delims=" %%i in (`"%vswhere%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "vsinstall=%%i"
if not defined vsinstall goto prerequisites
call "%vsinstall%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 -winsdk=10.0.28000.0 -no_logo
if errorlevel 1 goto failed
set "sdk=%ProgramFiles(x86)%\Windows Kits\10\UnionMetadata\10.0.28000.0\Windows.winmd"
set "facades=%ProgramFiles(x86)%\Reference Assemblies\Microsoft\Framework\.NETFramework\v4.8.1\Facades"
set "fx=%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319"
if not exist "%sdk%" goto prerequisites
if not exist "%facades%\System.Runtime.dll" goto prerequisites
set "obj=build\release-objects"
set "bundle=build\release\OpenASHA"
if not exist "%obj%\" mkdir "%obj%"
if not exist "%bundle%\build\" mkdir "%bundle%\build"
set "cpp=/nologo /EHsc /W4 /WX /std:c++17 /MT /O2 /guard:cf /DWIN32_LEAN_AND_MEAN"
cl %cpp% /Fo"%obj%\exclusive-radio.obj" /Fe"%bundle%\build\exclusive-radio.exe" tools\exclusive-radio.cpp /link advapi32.lib /Brepro
if errorlevel 1 goto failed
cl %cpp% /Fo"%obj%\radio-service.obj" /Fe"%bundle%\build\radio-service.exe" tools\radio-service.cpp /link advapi32.lib /Brepro
if errorlevel 1 goto failed
cl %cpp% /Fo"%obj%\speaker-guard.obj" /Fe"%bundle%\build\speaker-level.exe" tools\speaker-guard.cpp /link /Brepro
if errorlevel 1 goto failed
cl %cpp% /Fo"%obj%\mix-status.obj" /Fe"%bundle%\build\mix-status.exe" tools\mix-status.cpp /link ole32.lib /Brepro
if errorlevel 1 goto failed
cl %cpp% /Fo"%obj%\live-audio.obj" /Fe"%bundle%\build\live-audio.exe" tools\live-audio.cpp /link /Brepro
if errorlevel 1 goto failed
"%fx%\csc.exe" /nologo /optimize+ /platform:x64 /out:"%bundle%\build\RegisterListener.exe" tools\SetupListener.cs
if errorlevel 1 goto failed
"%fx%\csc.exe" /nologo /optimize+ /target:winexe /platform:x64 /out:"%bundle%\build\MediaPriority.exe" /reference:"%sdk%" /reference:"%facades%\System.Runtime.dll" /reference:"%facades%\System.Runtime.InteropServices.WindowsRuntime.dll" /reference:"%facades%\System.Runtime.InteropServices.dll" /reference:"%fx%\System.Runtime.WindowsRuntime.dll" /reference:System.Security.dll tools\MediaPriority.cs
if errorlevel 1 goto failed
"%fx%\csc.exe" /nologo /optimize+ /target:winexe /platform:x64 /main:OpenHearing.Dashboard /win32icon:assets\OpenASHA.ico /resource:tools\Listener.xaml,Listener.xaml /resource:tools\Tray.xaml,Tray.xaml /reference:"%fx%\WPF\PresentationFramework.dll" /reference:"%fx%\WPF\PresentationCore.dll" /reference:"%fx%\WPF\WindowsBase.dll" /reference:"%fx%\System.Xaml.dll" /out:"%bundle%\OpenASHA.exe" tools\Listener.cs tools\Dashboard.cs tools\Tray.cs tools\Preferences.cs tools\SavedSets.cs tools\SetDashboard.cs
if errorlevel 1 goto failed
set "python_command=py.exe -3.11-64"
%python_command% -B -V >nul 2>&1
if errorlevel 1 set "python_command=python.exe"
%python_command% -B -c "import sys, struct; sys.exit(int(sys.version_info[:2] != (3, 11) or struct.calcsize('P') != 8))"
if errorlevel 1 goto prerequisites
%python_command% -B tools\package-release.py
if errorlevel 1 goto failed
%python_command% -B tools\build-msi.py
if errorlevel 1 goto failed
popd
exit /b 0
:prerequisites
echo Install Visual Studio with Desktop development with C++, Windows SDK 10.0.28000.0 and .NET Framework 4.8.1 Developer Pack, plus Python 3.11 x64.
:failed
popd
exit /b 1
