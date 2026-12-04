@echo off
setlocal EnableExtensions

pushd "%~dp0" || exit /b 1

set "EXE_NAME=dv-clipboard.exe"
set "OUTPUT=%CD%\win\%EXE_NAME%"
set "NO_LAUNCH=0"

:parse_args
if "%~1"=="" goto :args_done
if /I "%~1"=="--no-launch" (
    set "NO_LAUNCH=1"
    shift
    goto :parse_args
)
echo [ERROR] Unknown argument: %~1 1>&2
echo Usage: %~nx0 [--no-launch] 1>&2
goto :failed

:args_done
echo [1/3] Stopping running DV-Clipboard (if any)...
set "WAS_RUNNING=0"
tasklist /FI "IMAGENAME eq %EXE_NAME%" 2>nul | find /I "%EXE_NAME%" >nul && set "WAS_RUNNING=1"
if "%WAS_RUNNING%"=="0" (
    echo   -^> Not running.
    goto :after_stop
)

taskkill /IM "%EXE_NAME%" >nul 2>&1
ping -n 2 127.0.0.1 >nul
tasklist /FI "IMAGENAME eq %EXE_NAME%" 2>nul | find /I "%EXE_NAME%" >nul && (
    taskkill /F /T /IM "%EXE_NAME%" >nul 2>&1
)

for /L %%I in (1,1,10) do (
    tasklist /FI "IMAGENAME eq %EXE_NAME%" 2>nul | find /I "%EXE_NAME%" >nul
    if errorlevel 1 goto :stopped
    ping -n 2 127.0.0.1 >nul
)
echo [ERROR] Could not stop running %EXE_NAME%. 1>&2
goto :failed

:stopped
echo   -^> Stopped running instance.

:after_stop
echo [2/3] Building and exporting portable executable into "%OUTPUT%"...
call "%~dp0build-win.bat" || goto :failed

if not exist "%OUTPUT%" (
    echo [ERROR] Expected executable not found at "%OUTPUT%". 1>&2
    goto :failed
)

echo [3/3] Done!
echo [SUCCESS] Built portable exe: "%OUTPUT%"

if "%NO_LAUNCH%"=="0" (
    start "" "%OUTPUT%"
)

popd
exit /b 0

:failed
echo [ERROR] Build failed. 1>&2
popd
exit /b 1
