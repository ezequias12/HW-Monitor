# Adds HW Monitor to the Start menu of the current user. No elevation involved.
[CmdletBinding()]
param([switch]$Uninstall)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$exe = Join-Path $root "hw-monitor.exe"
$path = Join-Path ([Environment]::GetFolderPath("Programs")) "HW Monitor.lnk"

if ($Uninstall) {
    if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path }
    Write-Host "Removed $path"
    return
}
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Missing hw-monitor.exe. Run build.ps1 first." }
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($path)
$link.TargetPath = $exe
$link.WorkingDirectory = $root
$link.IconLocation = "$exe,0"
$link.Description = "Monitor de hardware y widgets de escritorio"
$link.Save()
Write-Host "Created $path"
