param(
    [ValidateRange(10, 86400)][int]$DurationSeconds = 86400,
    [ValidateRange(50, 60000)][int]$PacingMilliseconds = 250,
    [ValidateRange(1, 3600)][int]$CheckpointSeconds = 60,
    [ValidateRange(1024, 65535)][int]$Port = 18105,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 120,
    [ValidateRange(1, 100)][int]$MaxConsecutiveReferenceFailures = 3,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
$worker = Join-Path $PSScriptRoot 'endurance-background-worker.ps1'
$pwsh = (Get-Command pwsh -ErrorAction Stop).Source
$start = [Diagnostics.ProcessStartInfo]::new()
$start.FileName = $pwsh
$start.UseShellExecute = $true
$start.CreateNoWindow = $true
$start.WindowStyle = [Diagnostics.ProcessWindowStyle]::Hidden
foreach ($argument in @(
    '-NoProfile', '-File', $worker,
    '-DurationSeconds', [string]$DurationSeconds,
    '-PacingMilliseconds', [string]$PacingMilliseconds,
    '-CheckpointSeconds', [string]$CheckpointSeconds,
    '-Port', [string]$Port,
    '-StartupTimeoutSeconds', [string]$StartupTimeoutSeconds,
    '-MaxConsecutiveReferenceFailures', [string]$MaxConsecutiveReferenceFailures,
    '-EnvFile', $EnvFile
)) {
    $start.ArgumentList.Add($argument)
}

$process = [Diagnostics.Process]::Start($start)
if ($null -eq $process) { throw 'endurance background worker did not start' }
Write-Output 'ENDURANCE_BACKGROUND_STARTED=True'
Write-Output "ENDURANCE_BACKGROUND_PROCESS_ID=$($process.Id)"
