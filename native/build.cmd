@echo off
setlocal
pushd "%~dp0.." || exit /b 1
call native\service\build.cmd || exit /b 1
for /f "usebackq delims=" %%v in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "vs=%%v"
if not defined vs exit /b 2
call "%vs%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 -no_logo -winsdk=10.0.28000.0
if errorlevel 1 exit /b 1
pwsh.exe -NoProfile -File native\compile.ps1
if errorlevel 1 exit /b 1
popd
