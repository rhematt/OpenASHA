@echo off
setlocal
pushd "%~dp0..\.." || exit /b 1
set "vswhere=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%vswhere%" goto missing
for /f "delims=" %%i in ('"%vswhere%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath') do set "vsinstall=%%i"
if not defined vsinstall goto missing
call "%vsinstall%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 -winsdk=10.0.28000.0 -no_logo
if errorlevel 1 goto failed
set "out=build\native"
set "obj=%out%\service-objects"
if not exist "%obj%\" mkdir "%obj%" || goto failed
set "flags=/nologo /std:c17 /W4 /WX /MT /O2 /guard:cf /sdl /utf-8 /Zc:preprocessor"
for %%i in (client identity device broker setup) do (
  cl.exe %flags% /c /Fo"%obj%\%%i.obj" native\service\%%i.c
  if errorlevel 1 goto failed
)
lib.exe /nologo /out:"%out%\openasha_service.lib" "%obj%\client.obj" "%obj%\identity.obj" "%obj%\device.obj"
if errorlevel 1 goto failed
rc.exe /nologo /fo "%obj%\service.res" native\service\service.rc
if errorlevel 1 goto failed
link.exe /nologo "%obj%\service.res" /out:"%out%\OpenASHA.Radio.exe" "%obj%\identity.obj" "%obj%\device.obj" "%obj%\broker.obj" "%obj%\setup.obj" /subsystem:windows /entry:wmainCRTStartup /manifest:embed /manifestuac:"level='asInvoker' uiAccess='false'" /guard:cf /dependentloadflag:0x800 /cetcompat /dynamicbase /nxcompat /highentropyva /Brepro advapi32.lib cfgmgr32.lib setupapi.lib newdev.lib shell32.lib ole32.lib uuid.lib
if errorlevel 1 goto failed
popd
exit /b 0
:missing
echo Required: Microsoft Visual C++ x64 build tools and Windows SDK 10.0.28000.0. 1>&2
:failed
popd
exit /b 1
