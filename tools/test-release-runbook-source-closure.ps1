$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$runbook = Join-Path $rust 'docs\operations\release-evidence.md'
if (-not (Test-Path -LiteralPath $runbook -PathType Leaf)) {
    throw 'release evidence runbook is missing'
}

$body = Get-Content -LiteralPath $runbook -Raw
$references = @([regex]::Matches(
    $body,
    '(?<![A-Za-z0-9_.-])tools/[A-Za-z0-9._/-]+\.(?:ps1|sh)'
) | ForEach-Object Value | Sort-Object -Unique)
if ($references.Count -lt 1) { throw 'release runbook has no executable tool references' }

$missing = @()
foreach ($reference in $references) {
    $path = Join-Path $rust $reference.Replace('/', [IO.Path]::DirectorySeparatorChar)
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { $missing += $reference }
}
if ($missing.Count -ne 0) {
    throw "release runbook tool source closure failed for $($missing.Count) reference(s)"
}

$portable = @(
    'test-durable-state-recovery.ps1',
    'test-endurance.ps1',
    'test-performance-smoke.ps1',
    'test-postgis-rehearsal.ps1',
    'test-process-restart-recovery.ps1',
    'test-reload-performance-smoke.ps1',
    'test-reload-under-load.ps1',
    'test-tile-cache-corruption-recovery.ps1',
    'test-tile-cache-eviction.ps1'
)
foreach ($name in $portable) {
    $content = Get-Content -LiteralPath (Join-Path $PSScriptRoot $name) -Raw
    if ($content -notmatch '(?m)^\$rust = \$root\r?$' -or
        $content -match "Join-Path \`$root 'rust'") {
        throw 'release runbook tool retains an orchestration-only Rust root assumption'
    }
}

$helpers = @(
    'endurance-background-worker.ps1',
    'endurance-qualification-binding.ps1',
    'endurance-task-contract.ps1',
    'owned-candidate-environment.ps1'
)
foreach ($name in $helpers) {
    if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot $name) -PathType Leaf)) {
        throw 'release runbook helper source closure failed'
    }
}

Write-Output "RELEASE_RUNBOOK_TOOL_REFERENCE_COUNT=$($references.Count)"
Write-Output 'RELEASE_RUNBOOK_SOURCE_CLOSURE_GATE=PASS'
