$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'endurance-task-contract.ps1')

$base = '-NoProfile -File runner.ps1 -DurationSeconds 86400 -MaximumReferenceErrors 0 ' +
    '-MaximumCandidateErrors 0 -MinimumFreeMemoryMiB 4096 -SkipBuild'
$updated = Get-UpdatedEnduranceTaskArguments -Arguments $base
Assert-EnduranceTaskActionContract -Arguments $updated

$updatedAgain = Get-UpdatedEnduranceTaskArguments -Arguments $updated
if (-not [string]::Equals($updated, $updatedAgain, [StringComparison]::Ordinal)) {
    throw 'scheduled endurance task argument update is not idempotent'
}

$wrongStart = $updated -replace '-MinimumStartFreeMemoryMiB 16384', '-MinimumStartFreeMemoryMiB 8192'
$corrected = Get-UpdatedEnduranceTaskArguments -Arguments $wrongStart
Assert-EnduranceTaskActionContract -Arguments $corrected

foreach ($invalid in @(
        ($updated + ' -MinimumStartFreeMemoryMiB 16384'),
        ($updated + ' -ResumeFromCheckpoint'),
        ($updated -replace '-MinimumFreeMemoryMiB 4096', '-MinimumFreeMemoryMiB 0'),
        ($updated -replace '-DurationSeconds 86400', '-DurationSeconds 60')
    )) {
    $failedClosed = $false
    try {
        $candidate = Get-UpdatedEnduranceTaskArguments -Arguments $invalid
        Assert-EnduranceTaskActionContract -Arguments $candidate
    } catch {
        $failedClosed = $true
    }
    if (-not $failedClosed) { throw 'scheduled endurance task mutation was not rejected' }
}

$updaterSource = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'update-endurance-scheduled-task.ps1') -Raw
if ($updaterSource -match '(?i)Start-ScheduledTask|schtasks(?:\.exe)?\s+/run') {
    throw 'scheduled endurance task updater must not start the task'
}
if ($updaterSource -match '\[string\]\s*\$Password|param\([^)]*Password') {
    throw 'scheduled endurance task updater must not accept a plaintext password parameter'
}

$runbookPath = Join-Path $PSScriptRoot '..\docs\operations\revision4-manual-endurance.md'
$runbook = Get-Content -LiteralPath $runbookPath -Raw
$requiredRemoteHostContracts = @(
    'test-reference-wcs-qualification.ps1 -Mode WmsOnly -Iterations 10000',
    'test-reference-wcs-qualification.ps1 -Mode WcsOnly -Iterations 10000',
    'test-reference-wcs-qualification.ps1 -Mode Mixed -Iterations 1000',
    'test-endurance.ps1 -DurationSeconds 300',
    '-MaximumReferenceErrors 0 -MaximumCandidateErrors 0',
    '-MinimumStartFreeMemoryMiB 16384 -MinimumFreeMemoryMiB 4096 -SkipBuild',
    'capture-reference-raster-cache-qualification.ps1 -LibraryDirectory',
    'test-endurance-release-binding-preflight.ps1 -Port 18114',
    'prepare-revision4-remote-host-bundle.ps1 -OutputDirectory',
    'verify-revision4-remote-host-bundle.ps1 -BundleDirectory',
    'target/endurance-failures/<id>/checkpoint.json',
    '다른 PC에서 binary를 다시 build하지 않는다'
)
foreach ($contract in $requiredRemoteHostContracts) {
    if (-not $runbook.Contains($contract, [StringComparison]::Ordinal)) {
        throw 'remote endurance host runbook contract is incomplete'
    }
}
if (-not $runbook.Contains('`-Iterations 4000`은 16,000 requests', [StringComparison]::Ordinal)) {
    throw 'remote endurance host mixed-workload cardinality warning is missing'
}

Write-Output 'ENDURANCE_SCHEDULED_TASK_CONTRACT_GATE=PASS'
