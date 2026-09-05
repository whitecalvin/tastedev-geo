param(
    [string]$OutputRoot = (Join-Path $PSScriptRoot '..\target\live-differential\reference-current'),
    [string]$ReportPath = (Join-Path $PSScriptRoot '..\target\live-differential\reference-current-vs-baseline.json')
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$evidenceRoot = [IO.Path]::GetFullPath((Join-Path $root 'target\live-differential'))
$resolvedOutput = [IO.Path]::GetFullPath($OutputRoot)
if (-not $resolvedOutput.StartsWith($evidenceRoot, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'live reference output escaped the evidence root'
}
if (Test-Path -LiteralPath $resolvedOutput) {
    Remove-Item -LiteralPath $resolvedOutput -Recurse -Force
}

& (Join-Path $PSScriptRoot 'capture-reference.ps1') -OutputRoot $resolvedOutput -MaxAttempts 1
if ($LASTEXITCODE -ne 0) { throw 'live reference capture failed' }
& (Join-Path $PSScriptRoot 'test-reference-fixtures.ps1') -FixtureRoot $resolvedOutput
if ($LASTEXITCODE -ne 0) { throw 'live reference fixture validation failed' }
& (Join-Path $PSScriptRoot 'compare-live-captures.ps1') `
    -CandidateRoot $resolvedOutput `
    -ReportPath $ReportPath `
    -RequireExact
if ($LASTEXITCODE -ne 0) { throw 'live reference baseline comparison failed' }

Write-Output 'LIVE_REFERENCE_BASELINE_GATE=PASS'
$global:LASTEXITCODE = 0
