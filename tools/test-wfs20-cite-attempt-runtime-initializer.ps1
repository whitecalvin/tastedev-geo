$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$initializer = Join-Path $PSScriptRoot 'initialize-wfs20-cite-attempt-runtime.ps1'
$launcher = Join-Path $PSScriptRoot 'start-wfs20-cite-attempt-postgis.ps1'
$initializerText = Get-Content -LiteralPath $initializer -Raw -Encoding UTF8
foreach ($required in @(
        "@('data_dir', 'cache', 'history', 'logs', 'results', 'state')",
        'official-wfs20/history/feature-history.json',
        'official-combined',
        'suite_scoped_data_directories',
        'runtime-preparation-state.json',
        'attempt runtime must not already exist',
        'history_zero_state = $true'
    )) {
    if (-not $initializerText.Contains($required, [StringComparison]::Ordinal)) {
        throw 'attempt runtime initializer contract is incomplete'
    }
}

$output = & pwsh -NoProfile -File $initializer -SelfTest 2>&1 | Out-String
if ($LASTEXITCODE -ne 0 -or
    $output -notmatch '"required_runtime_directory_count"\s*:\s*6' -or
    $output -notmatch '"history_location"\s*:\s*"PASS"' -or
    $output -notmatch '"history_zero_state"\s*:\s*"PASS"' -or
    $output -notmatch '"suite_scoped_data_directories"\s*:\s*"PASS"' -or
    $output -notmatch '"repeat_initialization_rejected"\s*:\s*true' -or
    $output -notmatch '"fixture_started"\s*:\s*false') {
    throw 'attempt runtime initializer self-test failed'
}

$launcherText = Get-Content -LiteralPath $launcher -Raw -Encoding UTF8
foreach ($required in @(
        'runtime-preparation-state.json',
        'history/feature-history.json',
        'attempt runtime history is not zero-state'
    )) {
    if (-not $launcherText.Contains($required, [StringComparison]::Ordinal)) {
        throw 'fixture launcher does not enforce initialized runtime state'
    }
}

Write-Output 'WFS20_ATTEMPT_RUNTIME_INITIALIZER_TEST=PASS'
Write-Output 'WFS20_ATTEMPT_RUNTIME_REQUIRED_DIRECTORY_COUNT=6'
Write-Output 'WFS20_ATTEMPT_RUNTIME_FIXTURE_STARTED=FALSE'
