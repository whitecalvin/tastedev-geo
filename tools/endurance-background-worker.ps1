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
$runner = Join-Path $PSScriptRoot 'test-endurance.ps1'

try {
    & $runner -DurationSeconds $DurationSeconds `
        -PacingMilliseconds $PacingMilliseconds `
        -CheckpointSeconds $CheckpointSeconds `
        -Port $Port `
        -StartupTimeoutSeconds $StartupTimeoutSeconds `
        -MaxConsecutiveReferenceFailures $MaxConsecutiveReferenceFailures `
        -EnvFile $EnvFile `
        -SkipBuild *> $null
    exit $LASTEXITCODE
} catch {
    exit 1
}
