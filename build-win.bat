@echo off
setlocal

pushd "%~dp0" || exit /b 1
set "TARGET=x86_64-pc-windows-msvc"
if not defined CARGO_TARGET_DIR set "CARGO_TARGET_DIR=src-tauri\target"
for %%I in ("%CARGO_TARGET_DIR%") do set "CARGO_TARGET_DIR=%%~fI"
set "BUILT_EXE=%CARGO_TARGET_DIR%\%TARGET%\release\dv-clipboard.exe"
set "OUTPUT=%CD%\win\dv-clipboard.exe"

echo [1/3] Checking build dependencies...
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

echo [2/3] Building DV-Clipboard for Windows x64...
call npm.cmd run tauri -- build --target "%TARGET%" --no-bundle || goto :failed

echo [3/3] Copying portable executable...
if not exist "win\" mkdir "win" || goto :failed
copy /y "%BUILT_EXE%" "%OUTPUT%" >nul || goto :failed
echo [SUCCESS] "%OUTPUT%"
popd
exit /b 0

:failed
echo [ERROR] Build failed. 1>&2
popd
exit /b 1
