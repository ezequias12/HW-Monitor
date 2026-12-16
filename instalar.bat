@echo off
setlocal
cd /d "%~dp0" || exit /b 1
set "PS=%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe"
if not exist "hw-monitor.exe" (
    "%PS%" -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1"
    if errorlevel 1 goto failed
)
"%PS%" -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\install.ps1"
if errorlevel 1 goto failed
echo Listo. Busca "HW Monitor" en el menu Inicio.
pause
exit /b 0
:failed
echo No se pudo completar la instalacion.
pause
exit /b 1
