@echo off
setlocal
cd /d "%~dp0" || exit /b 1
git pull --ff-only
if errorlevel 1 goto failed
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1"
if errorlevel 1 goto failed
echo Listo.
pause
exit /b 0
:failed
echo No se pudo actualizar.
pause
exit /b 1
