@echo off
title Remove Hey Gemini
if not exist "%~dp0remove.ps1" (
  echo remove.ps1 is not next to this file. Extract the whole zip file first.
  pause
  exit /b 1
)
(
  echo This removes Smooth Voice Helper. The Windows taskbar comes back. Python, the Visual C++ runtime, the Antigravity CLI and your own settings and notes stay.
  choice /M "Remove it"
  if errorlevel 2 exit /b 0
  "%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0remove.ps1"
  echo.
  pause
  exit /b 0
)
