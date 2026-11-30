@echo off
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0pack-release.ps1"
set "pack_result=%errorlevel%"
pause
exit /b %pack_result%
