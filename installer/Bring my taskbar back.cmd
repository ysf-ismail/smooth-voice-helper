@echo off
title Bring my taskbar back
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0bring-taskbar-back.ps1"
echo.
pause
