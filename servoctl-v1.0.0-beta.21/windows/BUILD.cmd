@echo off
setlocal
cd /d "%~dp0.."
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust is not installed. Open https://rustup.rs , run the installer, then run this again.
  pause
  exit /b 1
)
echo Building servoctl (first time takes a few minutes)...
cargo build --release
if errorlevel 1 (
  echo.
  echo The build failed. Copy the text above to whoever maintains servoctl.
  pause
  exit /b 1
)
copy /y target\release\servoctl.exe "%~dp0servoctl.exe" >nul
echo.
echo Done: servoctl.exe is in the windows folder. Double-click it to start.
pause
