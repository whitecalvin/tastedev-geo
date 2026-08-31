$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$rust = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$policyPath = Join-Path $rust 'docs\ogc-cite-applicability-policy.json'
$writerPath = Join-Path $PSScriptRoot 'write-ogc-cite-applicability-evidence.ps1'

$policy = Get-Content -LiteralPath $policyPath -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
if ([int]$policy.schema_version -ne 1 -or [string]$policy.profile_id -cne 'native-windows-v1' -or
    @($policy.suites).Count -ne 2) {
    throw 'OGC CITE applicability policy root is invalid'
}
$wfs = @($policy.suites | Where-Object suite_id -CEQ 'ets-wfs20')
$wmts = @($policy.suites | Where-Object suite_id -CEQ 'ets-wmts10')
if ($wfs.Count -ne 1 -or $wmts.Count -ne 1 -or
    ($wfs[0].groups | Measure-Object passed -Sum).Sum -ne 290 -or
    ($wfs[0].groups | Measure-Object skipped -Sum).Sum -ne 522 -or
    ($wmts[0].skip_categories | Measure-Object count -Sum).Sum -ne 17) {
    throw 'OGC CITE applicability policy accounting is invalid'
}
$writer = Get-Content -LiteralPath $writerPath -Raw -Encoding UTF8
foreach ($required in @(
        'candidate_set_manifest_sha256', 'candidate_binary_sha256',
        'WFS 2.0 group accounting does not reconcile',
        'WMTS 1.0 skip disposition differs from policy',
        '[IO.FileMode]::CreateNew', 'release_eligible = $false'
    )) {
    if (-not $writer.Contains($required, [StringComparison]::Ordinal)) {
        throw "OGC CITE applicability writer omits: $required"
    }
}
Write-Output 'OGC_CITE_APPLICABILITY_POLICY_ACCOUNTING=PASS'
Write-Output 'OGC_CITE_APPLICABILITY_POLICY_GATE=PASS'
