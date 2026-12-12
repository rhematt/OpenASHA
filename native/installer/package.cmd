@echo off
setlocal
pushd "%~dp0..\.." || exit /b 1
set "vswhere=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%vswhere%" goto missing
for /f "delims=" %%i in ('"%vswhere%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath') do set "vsinstall=%%i"
if not defined vsinstall goto missing
call "%vsinstall%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 -winsdk=10.0.28000.0 -no_logo
if errorlevel 1 goto failed
if not exist "build\native\package\OpenASHA.exe" (
  echo Missing build\native\package\OpenASHA.exe. Build the native package first. 1>&2
  goto failed
)
set "stage=build\native\installer"
if not exist "%stage%\" mkdir "%stage%" || goto failed
cl.exe /nologo /std:c17 /W4 /WX /MT /O2 /guard:cf /sdl /utf-8 /Zc:preprocessor /Fo"%stage%\\" /Fe"%stage%\make-msi.exe" native\installer\database.c native\installer\wizard.c /link msi.lib ole32.lib /guard:cf /Brepro
if errorlevel 1 goto failed
copy /y "assets\OpenASHA.ico" "%stage%\icon.ico" >nul || goto failed
pushd "%stage%" || goto failed
make-msi.exe prepare || goto stage_failed
"%SystemRoot%\System32\makecab.exe" /F payload.ddf || goto stage_failed
make-msi.exe assemble || goto stage_failed
copy /y "preview.msi" "..\OpenASHA-Native-x64.msi" >nul || goto stage_failed
popd
echo Windows Installer package: build\native\OpenASHA-Native-x64.msi
popd
exit /b 0
:stage_failed
popd
goto failed
:missing
echo Required: Microsoft Visual C++ x64 build tools and Windows SDK 10.0.28000.0. 1>&2
:failed
popd
exit /b 1
