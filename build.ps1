# Builds the monitor and the sensor helper and leaves both next to this script.
# If the app is open, it is closed for a moment.
[CmdletBinding()]
param([switch]$Test)

$ErrorActionPreference = "Stop"
Push-Location $PSScriptRoot
$old = @{}
foreach ($name in "CARGO_HOME", "RUSTUP_HOME", "PATH", "CARGO_ENCODED_RUSTFLAGS") {
    $old[$name] = [Environment]::GetEnvironmentVariable($name)
}
try {
    $tools = Join-Path $PSScriptRoot "target\build-tools"
    if (!(Get-Command cargo -ErrorAction SilentlyContinue) -and (Test-Path "$tools\cargo\bin\cargo.exe")) {
        $env:CARGO_HOME = "$tools\cargo"
        $env:RUSTUP_HOME = "$tools\rustup"
        $env:PATH = "$tools\cargo\bin;$tools\mingw64\bin;$env:PATH"
    }
    if (!(Get-Command cargo -ErrorAction SilentlyContinue)) { throw "Install Rust from https://rustup.rs first." }
    if ($Test) {
        cargo test --locked --workspace
        if ($LASTEXITCODE) { throw "Tests failed." }
    }
    cargo build --locked --release --workspace
    if ($LASTEXITCODE) { throw "Release build failed." }
    $app = Join-Path $PSScriptRoot "hw-monitor.exe"
    # Compare by path: another program may use the same file name.
    $running = { Get-Process hw-monitor -ErrorAction SilentlyContinue | Where-Object Path -eq $app }
    $open = [bool](& $running)
    if ($open) {
        Start-Process -FilePath "target\release\hw-monitor.exe" -ArgumentList "--quit" -Wait
        if (& $running) { throw "Choose Salir in the tray menu and try again." }
    }
    foreach ($name in "hw-monitor.exe", "hw-sensors.exe") {
        $target = Join-Path $PSScriptRoot $name
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot "target\release\$name") -Destination $target -Force
        Write-Host "Ready: $target"
    }
    if ($open) { Start-Process -FilePath $app -ArgumentList "--tray" }
} finally {
    foreach ($name in $old.Keys) { [Environment]::SetEnvironmentVariable($name, $old[$name]) }
    Pop-Location
}
