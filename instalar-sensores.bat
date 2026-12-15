@echo off
setlocal
echo HW Monitor necesita un driver firmado (PawnIO) para leer la temperatura del CPU.
echo Windows va a pedir permiso de administrador una sola vez.
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\install-sensors.ps1" %*
if errorlevel 1 (echo No se pudo completar la instalacion.) else (echo Listo.)
pause
