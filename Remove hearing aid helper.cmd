@echo off
setlocal
pushd "%~dp0" || exit /b 1
echo Close OpenASHA and wait for Windows Bluetooth before removing the helper.
choice.exe /c YN /n /m "Remove the helper? [Y/N] "
if not "%errorlevel%"=="1" goto cancelled
build\RegisterListener.exe remove
if errorlevel 1 goto failed
echo Helper removed. Your saved sets are still available.
popd
pause
exit /b 0
:cancelled
popd
exit /b 0
:failed
echo Could not remove the helper. Check that Windows Bluetooth is running.
popd
pause
exit /b 1
