param()

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$results = Join-Path $root '.runtime\ogc-cite-exact-v013-attempt50-results'
$candidate = Join-Path $root '.runtime\ogc-final-seven-candidate\bin\tastegeo-server.exe'
$bindingPath = Join-Path $root `
    '.runtime\ogc-final-seven-candidate\evidence\source-bound-candidate-binding.json'
$checkpointPath = Join-Path $results 'candidate-set-failure.json'
$requiredPrefix = @('ets-wms11', 'ets-wms13', 'ets-wfs10', 'ets-wfs11')
$expected = @{
    'ets-wms11' = @(92, 92)
    'ets-wms13' = @(231, 231)
    'ets-wfs10' = @(290, 290)
    'ets-wfs11' = @(99, 99)
}

foreach ($path in @($results, $candidate, $bindingPath, $checkpointPath)) {
    if (-not (Test-Path -LiteralPath $path)) {
        throw 'reusable OGC CITE prefix input is missing'
    }
}

$binding = Get-Content -LiteralPath $bindingPath -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
$candidateDigest = (Get-FileHash -LiteralPath $candidate -Algorithm SHA256).Hash.ToLowerInvariant()
if ([string]$binding.source_commit -cne 'b7ee4f716657e377f19c4648353cde2d631a0173' -or
    [string]$binding.candidate_binary_sha256 -cne $candidateDigest -or
    [int]$binding.build_count -ne 1 -or -not [bool]$binding.source_unchanged_after_build) {
    throw 'reusable OGC CITE candidate source/binary binding is invalid'
}

$checkpoint = Get-Content -LiteralPath $checkpointPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16
$completed = @($checkpoint.completed_suite_ids | ForEach-Object { [string]$_ })
if ([string]$checkpoint.status -cne 'failed' -or [bool]$checkpoint.resumable -or
    [string]$checkpoint.source_commit -cne [string]$binding.source_commit -or
    [string]$checkpoint.candidate_binary_sha256 -cne ('sha256:' + $candidateDigest) -or
    [int]$checkpoint.completed_suite_count -ne $requiredPrefix.Count -or
    [string]$checkpoint.failed_suite_id -cne 'ets-wfs20' -or
    @(Compare-Object $completed $requiredPrefix -SyncWindow 0).Count -ne 0) {
    throw 'reusable OGC CITE prefix checkpoint is invalid'
}

foreach ($suiteId in $requiredPrefix) {
    $suiteDirectory = Join-Path $results $suiteId
    $manifestPath = Join-Path $suiteDirectory 'execution-manifest.json'
    $manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 |
        ConvertFrom-Json -Depth 16
    $counts = $expected[$suiteId]
    if ([string]$manifest.suite_id -cne $suiteId -or
        [string]$manifest.candidate_binary_sha256 -cne $candidateDigest -or
        [long]$manifest.total -ne $counts[0] -or [long]$manifest.passed -ne $counts[1] -or
        [long]$manifest.failed -ne 0 -or [long]$manifest.inherited_failure -ne 0 -or
        [long]$manifest.not_tested -ne 0 -or [long]$manifest.skipped -ne 0 -or
        -not [bool]$manifest.official_suite_passed -or [int]$manifest.exit_code -ne 0) {
        throw "reusable OGC CITE $suiteId result is not an exact PASS"
    }
    foreach ($artifact in @(
            @('earl-results.rdf', 'report_sha256'),
            @('ctl-summary.xml', 'summary_sha256')
        )) {
        $actual = (Get-FileHash -LiteralPath (Join-Path $suiteDirectory $artifact[0]) `
                -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($actual -cne [string]$manifest.($artifact[1])) {
            throw "reusable OGC CITE $suiteId artifact binding is invalid"
        }
    }
}

Write-Output 'OGC_CITE_REUSABLE_PREFIX_COUNT=4'
Write-Output 'OGC_CITE_PENDING_SUFFIX_COUNT=3'
Write-Output 'OGC_CITE_REUSABLE_PREFIX_TEST=PASS'
$global:LASTEXITCODE = 0
