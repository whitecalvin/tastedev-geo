param(
    [ValidateRange(1024, 65535)][int]$Port = 18114,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$runner = Join-Path $PSScriptRoot 'test-endurance.ps1'
$checkpoint = Join-Path $root 'target\endurance\checkpoint.json'
$summary = Join-Path $root 'target\endurance\summary.json'

function Get-OptionalDigest([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $null }
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}

$checkpointBefore = Get-OptionalDigest $checkpoint
$summaryBefore = Get-OptionalDigest $summary
$output = & (Get-Command pwsh -ErrorAction Stop).Source -NoProfile -File $runner `
    -DurationSeconds 86400 -Port $Port -StartupTimeoutSeconds 5 `
    -MinimumStartFreeMemoryMiB 1048576 -MinimumFreeMemoryMiB 4096 `
    -SkipBuild -EnvFile $EnvFile 2>&1 | Out-String
$exitCode = $LASTEXITCODE
if ($exitCode -eq 0 -or $output -notmatch 'host free memory is below the endurance fresh-start minimum') {
    throw 'release binding preflight did not reach the memory fail-closed boundary'
}
if ((Get-OptionalDigest $checkpoint) -ne $checkpointBefore -or
    (Get-OptionalDigest $summary) -ne $summaryBefore) {
    throw 'release binding preflight modified existing endurance evidence'
}
if (@(Get-NetTCPConnection -State Listen -LocalPort $Port -ErrorAction SilentlyContinue).Count -ne 0) {
    throw 'release binding preflight started a candidate listener'
}

Write-Output 'ENDURANCE_RELEASE_BINDING_PREFLIGHT_GATE=PASS'
