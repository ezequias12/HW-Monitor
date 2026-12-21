# Packs the portable app, one zip for each architecture:
# packaging\portable.ps1 -Built <folder with x64, arm64 and Rust.txt>
# The files are the ones of installer.iss. Keep both lists equal.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Built,
    [ValidateSet("x64", "arm64")][string[]]$Arch = @("x64", "arm64")
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$Built = (Resolve-Path $Built).Path

foreach ($a in $Arch) {
    $stage = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid())
    $app = Join-Path $stage "HW Monitor"
    try {
        New-Item -ItemType Directory $app, "$app\docs", "$app\licencias", "$app\skins" | Out-Null
        Copy-Item "$Built\$a\hw-monitor.exe" $app
        if ($a -eq "x64") {
            New-Item -ItemType Directory "$app\scripts" | Out-Null
            Copy-Item "$Built\x64\hw-sensors.exe", "$root\instalar-sensores.bat" $app
            Copy-Item "$root\scripts\install-sensors.ps1" "$app\scripts"
        }
        # The skins in "local" belong to whoever develops the app.
        Get-ChildItem "$root\skins" | Where-Object Name -ne "local" | Copy-Item -Destination "$app\skins" -Recurse
        Copy-Item "$root\docs\crear-skin.md", "$root\docs\formato-skin.md" "$app\docs"
        Copy-Item "$root\config.example.json" $app
        Copy-Item "$root\LICENSE" "$app\licencias\HW-Monitor.txt"
        Copy-Item "$root\ui\fonts\OFL.txt" "$app\licencias\Geist-Mono.txt"
        Copy-Item "$root\ui\icons\LICENSE.txt" "$app\licencias\Iconos.txt"
        Copy-Item "$root\helper\modules\COPYING" "$app\licencias\PawnIO-LGPL.txt"
        Copy-Item "$root\helper\modules\README.md" "$app\licencias\PawnIO.md"
        Copy-Item "$Built\Rust.txt" "$app\licencias"
        $zip = Join-Path $Built "HW-Monitor-Portable-$a.zip"
        Compress-Archive -Path $app -DestinationPath $zip -Force
        Write-Host "Ready: $zip"
    } finally {
        if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
    }
}
