@echo off
setlocal
pushd "%~dp0" || exit /b 1
echo Close OpenASHA before restoring Windows Bluetooth.
choice.exe /c YN /n /m "Restore Windows Bluetooth? [Y/N] "
if not "%errorlevel%"=="1" goto cancelled
build\exclusive-radio.exe request-restore
if errorlevel 1 goto failed
build\exclusive-radio.exe original
if errorlevel 1 goto failed
echo Windows Bluetooth is active.
popd
pause
exit /b 0
:cancelled
popd
exit /b 0
:failed
echo Restore failed. See the recovery steps in the OpenASHA documentation.
popd
pause
exit /b 1
