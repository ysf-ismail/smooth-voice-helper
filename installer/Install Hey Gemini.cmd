@echo off
rem Starts setup.ps1, which lies next to this file. "Bypass" counts for this one run only: nothing in Windows is changed.
title Install Hey Gemini
if not exist "%~dp0setup.ps1" (
  echo Please extract the whole zip file first: right click on it, "Extract All".
  echo Then start this file again from the extracted folder.
  echo.
  pause
  exit /b 1
)
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0setup.ps1" %*
echo.
pause
