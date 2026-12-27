@echo off
rem Does the whole release: closes KimDog, builds the Android app and the PC installer,
rem publishes both to the CDN, and saves the release to GitHub.
cd /d "%~dp0"

tasklist /fi "imagename eq kimdog-controller.exe" | find /i "kimdog-controller.exe" >nul
if errorlevel 1 goto build

echo Closing KimDog Controller...
rem Asked to close, not killed, so it can switch the lights and the motor off properly.
taskkill /im kimdog-controller.exe >nul 2>&1
for /l %%i in (1,1,20) do (
  timeout /t 1 /nobreak >nul
  tasklist /fi "imagename eq kimdog-controller.exe" | find /i "kimdog-controller.exe" >nul || goto build
)
echo.
echo KimDog Controller did not close. Right-click its tray icon, choose Exit, then run this again.
goto failed

:build
echo.
echo Building the Android app...
call npm run android
if errorlevel 1 (
  echo.
  echo The Android build failed, so nothing was published. Screenshot this window.
  goto failed
)

echo.
echo Building the PC app...
call npm run tauri build
if errorlevel 1 (
  echo.
  echo The build failed, so nothing was published. Screenshot this window.
  goto failed
)

echo.
echo Publishing...
call npm run publish
if errorlevel 1 (
  echo.
  echo The build worked but publishing did not finish. Screenshot this window.
  goto failed
)

echo.
echo Done. Both apps are published. Check above for any "Not saved to GitHub" warning.
pause
exit /b 0

:failed
echo.
pause
exit /b 1
