@echo off
rem Builds the signed installer, then publishes it to the CDN and GitHub.
cd /d "%~dp0"

tasklist /fi "imagename eq kimdog-controller.exe" | find /i "kimdog-controller.exe" >nul
if not errorlevel 1 (
  echo KimDog Controller is still open. Close it, including from the tray, then run this again.
  echo.
  pause
  exit /b 1
)

echo Building...
call npm run tauri build
if errorlevel 1 (
  echo.
  echo The build failed, so nothing was published. Screenshot this window.
  pause
  exit /b 1
)

echo.
echo Publishing...
call npm run publish
if errorlevel 1 (
  echo.
  echo The build worked but publishing did not finish. Screenshot this window.
  pause
  exit /b 1
)

echo.
echo Done. The new version is published. Check above for any "Not saved to GitHub" warning.
pause
