# Extracts the portable app in a temporary folder and uses it from there.
# It opens no window and leaves nothing behind.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Zip,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][ValidateSet("x64", "arm64")][string]$Arch
)
$ErrorActionPreference = "Stop"
$folder = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid())
$app = Join-Path $folder "HW Monitor"
$exe = Join-Path $app "hw-monitor.exe"

function Assert($condition, $what) {
    if (!$condition) { throw "FAILED: $what" }
    Write-Host "ok: $what"
}
function Get-Output([string]$argument) {
    $out = Join-Path $folder "out.txt"
    $process = Start-Process $exe -ArgumentList $argument -RedirectStandardOutput $out -PassThru -Wait
    Assert ($process.ExitCode -eq 0) "$argument ends with 0"
    Get-Content $out -Raw
}

try {
    Expand-Archive $Zip $folder
    $bytes = [IO.File]::ReadAllBytes($exe)
    $machine = [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 0x3c) + 4)
    Assert ($machine -eq @{ x64 = 0x8664; arm64 = 0xAA64 }[$Arch]) "the app is for $Arch"
    Assert ((Test-Path "$app\hw-sensors.exe") -eq ($Arch -eq "x64")) "the sensor reader is only for x64"
    Assert (!(Test-Path "$app\config.json")) "it brings no settings that would replace those of the user"
    Assert (!(Test-Path "$app\skins\local")) "it brings no local skins"
    Assert ((Get-Output "--version").Trim() -eq $Version) "it is version $Version"
    Assert ((Get-Output "--once") -match "(?m)^memory\.ram\s+\d") "it reads the memory"
    $skins = Get-ChildItem "$app\skins" -Recurse -Filter "skin.toml"
    Assert ($skins.Count -ge 9) "it brings the skins ($($skins.Count))"
    foreach ($skin in $skins) {
        $process = Start-Process $exe -ArgumentList "--skin-check", "`"$($skin.DirectoryName)`"" -PassThru -Wait
        Assert ($process.ExitCode -eq 0) "the skin $($skin.Directory.Name) is drawn"
    }
    Write-Host "PORTABLE OK"
} finally {
    if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
}
