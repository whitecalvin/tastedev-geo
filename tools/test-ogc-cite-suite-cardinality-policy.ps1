$ErrorActionPreference = 'Stop'

$rust = Split-Path -Parent $PSScriptRoot
$manifest = Get-Content -LiteralPath (Join-Path $rust 'docs\ogc-cite-evidence.template.json') `
    -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
$statement = Get-Content -LiteralPath `
    (Join-Path $rust 'docs\ogc-cite-execution-statement.template.json') `
    -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
$policyPath = Join-Path $rust 'docs\ogc-cite-suite-policy.json'
$policy = Get-Content -LiteralPath $policyPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16
$policyDigest = 'sha256:' + (Get-FileHash -LiteralPath $policyPath -Algorithm SHA256).Hash.ToLowerInvariant()
$required = [ordered]@{
    'CITE-001-WMS11' = @('CITE-001', 'WMS', '1.1.1', 'ets-wms11')
    'CITE-001-WMS13' = @('CITE-001', 'WMS', '1.3.0', 'ets-wms13')
    'CITE-002-WFS10' = @('CITE-002', 'WFS', '1.0.0', 'ets-wfs10')
    'CITE-002-WFS11' = @('CITE-002', 'WFS', '1.1.0', 'ets-wfs11')
    'CITE-002-WFS20' = @('CITE-002', 'WFS', '2.0.0', 'ets-wfs20')
    'CITE-003-WMTS10' = @('CITE-003', 'WMTS', '1.0.0', 'ets-wmts10')
    'CITE-004-WCS10' = @('CITE-004', 'WCS', '1.0.0', 'ets-wcs10')
}

if ([int]$manifest.schema_version -ne 3 -or [int]$statement.schema_version -ne 2 -or
    [int]$policy.schema_version -ne 1 -or
    @($manifest.reports).Count -ne $required.Count -or
    @($statement.reports).Count -ne $required.Count -or
    @($policy.reports).Count -ne $required.Count) {
    throw 'OGC CITE templates do not represent all seven official suite reports'
}
$policyById = @{}
foreach ($report in @($policy.reports)) {
    $id = [string]$report.report_id
    if (-not $required.Contains($id) -or $policyById.ContainsKey($id) -or
        [string]$report.case_id -cne $required[$id][0] -or
        [string]$report.service -cne $required[$id][1] -or
        [string]$report.protocol_version -cne $required[$id][2] -or
        [string]$report.suite_id -cne $required[$id][3] -or
        [string]$report.suite_version -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$' -or
        [string]$report.suite_commit -notmatch '^[0-9a-f]{40}$') {
        throw 'OGC CITE checked-in suite policy is invalid'
    }
    $policyById[$id] = $report
}
if ([string]$policy.organization -cne 'opengeospatial' -or
    [string]$policy.teamengine.suite_id -cne 'teamengine' -or
    [string]$policy.teamengine.version -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$' -or
    [string]$policy.teamengine.commit -notmatch '^[0-9a-f]{40}$') {
    throw 'OGC CITE checked-in TEAM Engine policy is invalid'
}
foreach ($document in @($manifest, $statement)) {
    if ([string]$document.suite_policy_sha256 -cne $policyDigest -or
        [string]$document.teamengine_version -cne [string]$policy.teamengine.version -or
        [string]$document.teamengine_commit -cne [string]$policy.teamengine.commit) {
        throw 'OGC CITE template does not bind the checked-in suite policy'
    }
    $seen = @{}
    foreach ($report in @($document.reports)) {
        $id = [string]$report.report_id
        if (-not $required.Contains($id) -or $seen.ContainsKey($id)) {
            throw 'OGC CITE template report identity is invalid or duplicated'
        }
        $expected = $required[$id]
        if ([string]$report.case_id -cne $expected[0] -or
            [string]$report.service -cne $expected[1] -or
            [string]$report.version -cne $expected[2] -or
            [string]$report.suite_id -cne $expected[3] -or
            [string]$report.suite_version -cne [string]$policyById[$id].suite_version -or
            [string]$report.suite_commit -cne [string]$policyById[$id].suite_commit) {
            throw 'OGC CITE template suite mapping is invalid'
        }
        $seen[$id] = $true
    }
}

$verifier = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'test-ogc-cite-evidence.ps1') `
    -Raw -Encoding UTF8
$component = Get-Content -LiteralPath `
    (Join-Path $PSScriptRoot 'write-ogc-conformance-component-evidence.ps1') `
    -Raw -Encoding UTF8
$sourcePreparerPath = Join-Path $PSScriptRoot 'prepare-ogc-cite-runner-sources.ps1'
if (-not (Test-Path -LiteralPath $sourcePreparerPath -PathType Leaf)) {
    throw 'OGC CITE exact-source preparer is missing'
}
$sourcePreparer = Get-Content -LiteralPath $sourcePreparerPath -Raw -Encoding UTF8
foreach ($pattern in @('$requiredReports', "'report_id'", "'suite_commit'", 'suite_policy_sha256',
        'OGC_CITE_EXTERNAL_REPORT_PASS=$count')) {
    if (-not $verifier.Contains($pattern, [StringComparison]::Ordinal)) {
        throw "OGC CITE verifier omits seven-suite contract: $pattern"
    }
}
if (-not $component.Contains('external_reports', [StringComparison]::Ordinal) -or
    -not $component.Contains('suite_policy_sha256', [StringComparison]::Ordinal)) {
    throw 'OGC component evidence does not materialize every suite report'
}
foreach ($pattern in @('ogc-cite-suite-policy.json', 'ls-tree -r --full-tree HEAD',
        "@('rev-parse', 'HEAD')",
        "@('config', '--local', 'core.longpaths', 'true')", 'Remove-OwnedSourceStaging',
        'ogc-cite-runner-source-manifest.json', 'OGC_CITE_RUNNER_SOURCE_PREPARER_GATE=PASS')) {
    if (-not $sourcePreparer.Contains($pattern, [StringComparison]::Ordinal)) {
        throw "OGC CITE exact-source preparer omits required contract: $pattern"
    }
}

$citeOutput = (& (Join-Path $PSScriptRoot 'test-ogc-cite-evidence.ps1') `
        -SelfTest 2>&1 | Out-String)
$componentOutput = (& (Join-Path $PSScriptRoot `
            'write-ogc-conformance-component-evidence.ps1') -SelfTest 2>&1 | Out-String)
$sourcePreparerOutput = (& $sourcePreparerPath -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $citeOutput -notmatch 'OGC_CITE_EVIDENCE_SELF_TEST=PASS' -or
    $componentOutput -notmatch 'OGC_CONFORMANCE_COMPONENT_EVIDENCE_SELF_TEST=PASS' -or
    $sourcePreparerOutput -notmatch 'OGC_CITE_RUNNER_SOURCE_PREPARER_SELF_TEST=PASS') {
    throw 'OGC CITE seven-suite behavior self-test failed'
}

Write-Output 'OGC_CITE_SUITE_CARDINALITY_POLICY_GATE=PASS'
