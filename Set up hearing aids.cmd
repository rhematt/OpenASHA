@echo off
setlocal
pushd "%~dp0" || exit /b 1
echo OpenASHA one-time setup
echo Select the built-in speakers as the default Windows output before continuing.
echo Setup checks your existing radio and installs an on-demand helper with approval.
echo To continue, enter Y when asked. To cancel, enter N.
choice.exe /c YN /n /m "Continue? [Y/N] "
if not "%errorlevel%"=="1" goto cancelled
if not exist "build\RegisterListener.exe" goto failed
build\exclusive-radio.exe detect
if errorlevel 1 goto failed
build\speaker-level.exe --check
if errorlevel 1 goto failed
call "Prepare OpenASHA.cmd"
if errorlevel 1 goto failed
build\live-audio.exe --probe
if errorlevel 1 goto failed
build\RegisterListener.exe install
if errorlevel 1 goto failed
build\exclusive-radio.exe original
if errorlevel 1 goto failed
echo Setup complete. Open OpenASHA.exe to add your hearing aids.
popd
pause
exit /b 0
:cancelled
popd
exit /b 0
:failed
echo Setup could not finish. Check the error above. No audio was started.
popd
pause
exit /b 1
