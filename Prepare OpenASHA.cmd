@echo off
setlocal
pushd "%~dp0" || exit /b 1
set "runtime=build\exclusive\venv\Scripts\python.exe"
set "runtime_check=import platform, sys; sys.exit(int(sys.version_info[:2] != (3, 11) or platform.machine().lower() != 'amd64'))"
if exist "%runtime%" goto check
py.exe -3.11-64 -B -c "%runtime_check%" >nul 2>&1
if errorlevel 1 goto python_path
py.exe -3.11-64 -B -m venv "build\exclusive\venv"
if errorlevel 1 goto failed
goto check
:python_path
python.exe -B -c "%runtime_check%" >nul 2>&1
if errorlevel 1 goto failed
python.exe -B -m venv "build\exclusive\venv"
if errorlevel 1 goto failed
:check
"%runtime%" -B -c "%runtime_check%"
if errorlevel 1 goto failed
"%runtime%" -B -m pip --version >nul 2>&1
if errorlevel 1 (
    "%runtime%" -B -m ensurepip --upgrade --default-pip
    if errorlevel 1 goto failed
)
"%runtime%" -B -m pip --disable-pip-version-check install --require-hashes --only-binary=:all: -r tools\requirements-win-x64.txt
if errorlevel 1 goto failed
"%runtime%" -B -m pip --disable-pip-version-check check
if errorlevel 1 goto failed
popd
exit /b 0
:failed
echo Preparation failed. OpenASHA requires 64-bit Python 3.11 on PATH or registered with the Windows Python launcher, plus access to the pinned Python packages.
popd
exit /b 1
