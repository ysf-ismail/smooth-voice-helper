@echo off
rem Is Gemini there, signed in, answering and locked as it should be? A few made-up sentences go to Google for it.
rem Gemini is switched on only if every line is PASS, and off if one says FAIL.
title Check Gemini
if not exist "%~dp0setup.ps1" (
  echo Please extract the whole zip file first: right click on it, "Extract All".
  echo.
  pause
  exit /b 1
)
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0setup.ps1" -CheckGemini
echo.
pause
