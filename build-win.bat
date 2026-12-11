@echo off
setlocal

pushd "%~dp0" || exit /b 1
echo [1/2] Checking build dependencies...
where npm.cmd >nul 2>&1 || (
    echo [ERROR] Install Node.js and npm first. 1>&2
    goto :failed
)
where cargo.exe >nul 2>&1 || (
    echo [ERROR] Install Rust and Cargo first. 1>&2
    goto :failed
)
if not exist "node_modules\.bin\tauri.cmd" (
    call npm.cmd ci || goto :failed
)

echo [2/2] Building and exporting DV-Clipboard for Windows x64...
call npm.cmd run build:win || goto :failed
popd
exit /b 0

:failed
echo [ERROR] Build failed. 1>&2
popd
exit /b 1
