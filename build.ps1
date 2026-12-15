# Builds the monitor and the sensor helper and leaves both next to this script.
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
    foreach ($name in "hw-monitor.exe", "hw-sensors.exe") {
        $target = Join-Path $PSScriptRoot $name
        # Compare by path: another program may use the same file name.
        if (Get-Process ([IO.Path]::GetFileNameWithoutExtension($name)) -ErrorAction SilentlyContinue | Where-Object Path -eq $target) {
            throw "Choose Salir in the tray menu before replacing $name."
        }
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot "target\release\$name") -Destination $target -Force
        Write-Host "Ready: $target"
    }
} finally {
    foreach ($name in $old.Keys) { [Environment]::SetEnvironmentVariable($name, $old[$name]) }
    Pop-Location
}
