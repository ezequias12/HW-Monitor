# Installs the PawnIO driver (if missing) and the elevated sensor helper.
# Needs administrator rights once. The monitor itself never runs elevated.
[CmdletBinding()]
param(
    [string]$UserSid,
    [string]$Log,
    [switch]$Probe,
    [switch]$Uninstall
)
$ErrorActionPreference = "Stop"
$task = "HW Monitor Sensors"
$version = "2.2.0"
$hash = "1F519A22E47187F70A1379A48CA604981C4FCF694F4E65B734AAA74A9FBA3032"
$url = "https://github.com/namazso/PawnIO.Setup/releases/download/$version/PawnIO_setup.exe"
# Only administrators can write here. A helper started with elevated rights
# from a user-writable folder could be replaced by any program.
$folder = Join-Path $env:ProgramFiles "HW Monitor"

$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$admin = ([Security.Principal.WindowsPrincipal]$identity).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (!$admin) {
    # Remember who asked: UAC may be answered with a different account.
    $arguments = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "`"$PSCommandPath`"", "-UserSid", $identity.User.Value)
    if ($Log) { $arguments += @("-Log", "`"$Log`"") }
    if ($Probe) { $arguments += "-Probe" }
    if ($Uninstall) { $arguments += "-Uninstall" }
    $process = Start-Process powershell.exe -Verb RunAs -ArgumentList $arguments -Wait -PassThru
    exit $process.ExitCode
}

function Stop-Helper {
    Stop-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue
    Get-Process hw-sensors -ErrorAction SilentlyContinue | Stop-Process -Force -Confirm:$false
    Start-Sleep -Milliseconds 300
}

function Test-PawnIO {
    $null -ne (Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO" -ErrorAction SilentlyContinue)
}

if ($Log) { Start-Transcript -LiteralPath $Log -Force | Out-Null }
$code = 0
try {
    if ($Uninstall) {
        Stop-Helper
        Unregister-ScheduledTask -TaskName $task -Confirm:$false -ErrorAction SilentlyContinue
        if (Test-Path -LiteralPath $folder) { Remove-Item -LiteralPath $folder -Recurse -Force -Confirm:$false }
        Write-Host "Helper removed. PawnIO may be used by other programs:"
        Write-Host "remove it from Settings > Apps if you no longer need it."
        return
    }

    $source = @("$PSScriptRoot\..\hw-sensors.exe", "$PSScriptRoot\hw-sensors.exe", "$PSScriptRoot\..\target\release\hw-sensors.exe") |
        Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
    if (!$source) { throw "Missing hw-sensors.exe. Run build.ps1 first." }
    New-Item -ItemType Directory -Path $folder -Force | Out-Null

    if (Test-PawnIO) {
        Write-Host "PawnIO is already installed."
    } else {
        $setup = Join-Path $folder "PawnIO_setup.exe"
        Write-Host "Downloading PawnIO $version..."
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $ProgressPreference = "SilentlyContinue"
        Invoke-WebRequest -Uri $url -OutFile $setup -UseBasicParsing
        if ((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash -ne $hash) { throw "Unexpected PawnIO checksum." }
        if ((Get-AuthenticodeSignature -LiteralPath $setup).Status -ne "Valid") { throw "Invalid PawnIO signature." }
        $process = Start-Process -FilePath $setup -ArgumentList "-install", "-silent" -Wait -PassThru
        Remove-Item -LiteralPath $setup -Force -Confirm:$false
        if ($process.ExitCode -eq 3010) { Write-Warning "Restart Windows to finish the PawnIO setup." }
        elseif ($process.ExitCode -ne 0) { throw "PawnIO setup failed with code $($process.ExitCode)." }
        Write-Host "PawnIO installed."
    }

    Stop-Helper
    $exe = Join-Path $folder "hw-sensors.exe"
    Copy-Item -LiteralPath $source -Destination $exe -Force

    if (!$UserSid) { $UserSid = $identity.User.Value }
    $account = (New-Object Security.Principal.SecurityIdentifier $UserSid).Translate([Security.Principal.NTAccount]).Value
    $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
        -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew
    # No trigger: the monitor starts it on demand and it exits on its own.
    Register-ScheduledTask -TaskName $task -Force `
        -Action (New-ScheduledTaskAction -Execute "`"$exe`"") `
        -Principal (New-ScheduledTaskPrincipal -UserId $account -LogonType Interactive -RunLevel Highest) `
        -Settings $settings `
        -Description "Reads CPU temperature and Intel GPU clock for HW Monitor." | Out-Null
    Write-Host "Helper installed in $folder"

    if ($Probe) {
        $out = Join-Path $folder "probe.txt"
        Start-Process -FilePath $exe -ArgumentList "--probe" -RedirectStandardOutput $out -Wait
        Get-Content -LiteralPath $out | Write-Host
        Remove-Item -LiteralPath $out -Force -Confirm:$false
    }
} catch {
    Write-Host "ERROR: $_"
    $code = 1
} finally {
    if ($Log) { Stop-Transcript | Out-Null }
}
exit $code
