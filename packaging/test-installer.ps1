# Installs, uses, updates and removes the app. For the machines of GitHub: it
# would replace the copy of whoever runs it.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Setup,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][ValidateSet("x64", "arm64")][string]$Arch
)
$ErrorActionPreference = "Stop"
if (!$env:CI) { throw "Only for CI." }
$app = Join-Path $env:LOCALAPPDATA "Programs\HW Monitor"
$exe = Join-Path $app "hw-monitor.exe"
$link = Join-Path ([Environment]::GetFolderPath("Programs")) "HW Monitor.lnk"
$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"

function Assert($condition, $what) {
    if (!$condition) { throw "FAILED: $what" }
    Write-Host "ok: $what"
}
function Invoke-Setup($file, [string[]]$more = @()) {
    $arguments = @("/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/LOG=$env:RUNNER_TEMP\setup.log") + @($more | Where-Object { $_ })
    $process = Start-Process $file -ArgumentList $arguments -PassThru
    if (!$process.WaitForExit(180000)) { throw "The installer did not end." }
    Assert ($process.ExitCode -eq 0) "$(Split-Path $file -Leaf) ends with 0"
}
function Get-App { Get-Process hw-monitor -ErrorAction SilentlyContinue | Where-Object Path -eq $exe }
function Get-Output([string]$argument) {
    $out = Join-Path $env:RUNNER_TEMP "out.txt"
    $process = Start-Process $exe -ArgumentList $argument -RedirectStandardOutput $out -PassThru -Wait
    Assert ($process.ExitCode -eq 0) "$argument ends with 0"
    Get-Content $out -Raw
}

Invoke-Setup $Setup
Assert ((Get-Output "--version").Trim() -eq $Version) "it is version $Version"
$bytes = [IO.File]::ReadAllBytes($exe)
$machine = [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 0x3c) + 4)
Assert ($machine -eq @{ x64 = 0x8664; arm64 = 0xAA64 }[$Arch]) "the app is for $Arch"
Assert ((Test-Path "$app\hw-sensors.exe") -eq ($Arch -eq "x64")) "the sensor reader is only for x64"
Assert (Test-Path $link) "it is in the Start menu"
Assert (!(Get-App)) "a silent installation opens nothing"
$entry = Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\* | Where-Object DisplayName -eq "HW Monitor"
Assert ($entry.DisplayVersion -eq $Version) "it is among the installed apps"

$readings = Get-Output "--once"
Write-Host $readings
Assert ($readings -match "(?m)^memory\.ram\s+\d") "it reads the memory"
Assert ($readings -match "(?m)^cpu\.load\s+\d") "it reads the processor"
$skinFiles = Get-ChildItem "$app\skins" -Recurse -Filter "skin.toml"
Assert ($skinFiles.Count -ge 9) "bundled skins are installed ($($skinFiles.Count))"
$skins = @()
foreach ($file in $skinFiles) {
    $dir = $file.Directory.FullName
    $rel = $dir.Substring("$app\skins\".Length).Replace('\', '/')
    $skins += $rel
    $process = Start-Process $exe -ArgumentList "--skin-check", "`"$dir`"" -PassThru -Wait
    Assert ($process.ExitCode -eq 0) "the skin $rel is drawn"
}

# With widgets of every source, and something of the user to keep.
@{ start_with_windows = $true; interval_ms = 500; widgets = @($skins | Select-Object -First 12 | ForEach-Object { @{ skin = $_ } }) } |
    ConvertTo-Json -Depth 5 | Set-Content "$app\config.json" -Encoding ascii
New-Item -ItemType Directory "$app\skins\mia" | Out-Null
Copy-Item "$app\skins\vercel\reloj\skin.toml" "$app\skins\mia"
Start-Process $exe
Start-Sleep 20
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$area = [Windows.Forms.SystemInformation]::VirtualScreen
$screen = New-Object Drawing.Bitmap $area.Width, $area.Height
[Drawing.Graphics]::FromImage($screen).CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
$screen.Save("$env:RUNNER_TEMP\screen.png")
Assert (Get-App) "it keeps running with $($skins.Count) widgets and the panel"
Assert ((Get-ItemProperty $run).HWMonitor -like "*$exe*") "it starts with Windows"
$before = (Get-App).Id

Invoke-Setup $Setup "/OPEN=1"
Start-Sleep 8
Assert ((Get-App) -and (Get-App).Id -ne $before) "an update closes it and opens it again"
Assert ((Get-Content "$app\config.json" -Raw | ConvertFrom-Json).interval_ms -eq 500) "an update keeps the settings"
Assert (Test-Path "$app\skins\mia\skin.toml") "an update keeps the skins of the user"

Invoke-Setup "$app\unins000.exe"
Start-Sleep 5
Assert (!(Get-App)) "removing it closes it"
Assert (!(Test-Path $exe) -and !(Test-Path $link)) "its files are gone"
Assert (!(Get-ItemProperty $run).HWMonitor) "it no longer starts with Windows"
Assert (Test-Path "$app\config.json") "a silent removal keeps the settings"
Write-Host "INSTALLER OK"
