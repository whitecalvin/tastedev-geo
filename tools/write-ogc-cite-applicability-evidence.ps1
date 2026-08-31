param(
    [Parameter(Mandatory)] [string]$CandidateSetDirectory,
    [Parameter(Mandatory)] [string]$OutputPath
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$rust = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$policyPath = Join-Path $rust 'docs\ogc-cite-applicability-policy.json'

function Get-RegularFile([string]$Path, [long]$MaximumBytes, [string]$Label) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or
        $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw "$Label is not a bounded regular file"
    }
    $item
}

function Read-Json([string]$Path, [long]$MaximumBytes, [string]$Label) {
    $item = Get-RegularFile $Path $MaximumBytes $Label
    $bytes = [IO.File]::ReadAllBytes($item.FullName)
    try {
        $text = [Text.Encoding]::UTF8.GetString($bytes)
        if ($text -match '[\x00-\x08\x0b\x0c\x0e-\x1f]') { throw "$Label contains control data" }
        $text | ConvertFrom-Json -Depth 24
    } finally { [Array]::Clear($bytes, 0, $bytes.Length) }
}

function Get-SuiteReport($Manifest, [string]$SuiteId) {
    $reports = @($Manifest.reports | Where-Object { [string]$_.suite_id -ceq $SuiteId })
    if ($reports.Count -ne 1) { throw "$SuiteId report cardinality is invalid" }
    $reports[0]
}

$candidateRoot = [IO.Path]::GetFullPath($CandidateSetDirectory)
$candidateItem = Get-Item -LiteralPath $candidateRoot -Force -ErrorAction Stop
if (-not $candidateItem.PSIsContainer -or $null -ne $candidateItem.LinkType) {
    throw 'candidate-set directory is invalid'
}
$policy = Read-Json $policyPath 1MB 'applicability policy'
$manifestPath = Join-Path $candidateRoot 'candidate-set-manifest.json'
$manifestItem = Get-RegularFile $manifestPath 1MB 'candidate-set manifest'
$manifest = Read-Json $manifestPath 1MB 'candidate-set manifest'
if ([int]$policy.schema_version -ne 1 -or [string]$policy.profile_id -cne 'native-windows-v1' -or
    @($policy.suites).Count -ne 2 -or [string]$manifest.status -cne 'pass' -or
    [int]$manifest.completed_suite_count -ne 7) {
    throw 'applicability root contract is invalid'
}

$wfsPolicy = @($policy.suites | Where-Object suite_id -CEQ 'ets-wfs20')
$wmtsPolicy = @($policy.suites | Where-Object suite_id -CEQ 'ets-wmts10')
if ($wfsPolicy.Count -ne 1 -or $wmtsPolicy.Count -ne 1) {
    throw 'applicability suite policy is invalid'
}
$wfsReport = Get-SuiteReport $manifest 'ets-wfs20'
$wmtsReport = Get-SuiteReport $manifest 'ets-wmts10'
foreach ($pair in @(@($wfsPolicy[0], $wfsReport), @($wmtsPolicy[0], $wmtsReport))) {
    if ([long]$pair[0].total -ne [long]$pair[1].total -or
        [long]$pair[0].passed -ne [long]$pair[1].passed -or
        [long]$pair[0].skipped -ne [long]$pair[1].skipped -or
        [string]$pair[1].verdict -cne 'pass') {
        throw 'suite result differs from the applicability policy'
    }
}

$wfsLog = Get-RegularFile (Join-Path $candidateRoot 'ets-wfs20\runner.log.sanitized.txt') `
    8MB 'WFS 2.0 sanitized log'
$wfsText = Get-Content -LiteralPath $wfsLog.FullName -Raw -Encoding UTF8
$observedGroups = @([regex]::Matches($wfsText,
        '(?m)^[ \t]*(?<name>[^\r\n]+?)[ \t]*\r?\n[ \t]*Passed: (?<passed>[0-9]+) \| Failed: 0 \| Skipped: (?<skipped>[0-9]+)[ \t]*$') |
    ForEach-Object {
        [pscustomobject]@{
            name = $_.Groups['name'].Value
            passed = [long]$_.Groups['passed'].Value
            skipped = [long]$_.Groups['skipped'].Value
        }
    })
if ($observedGroups.Count -ne @($wfsPolicy[0].groups).Count) {
    throw 'WFS 2.0 group cardinality differs from policy'
}
for ($index = 0; $index -lt $observedGroups.Count; $index++) {
    $expected = $wfsPolicy[0].groups[$index]
    $actual = $observedGroups[$index]
    if ([string]$actual.name -cne [string]$expected.name -or
        [long]$actual.passed -ne [long]$expected.passed -or
        [long]$actual.skipped -ne [long]$expected.skipped) {
        throw 'WFS 2.0 group disposition differs from policy'
    }
}
if (($observedGroups | Measure-Object passed -Sum).Sum -ne [long]$wfsReport.passed -or
    ($observedGroups | Measure-Object skipped -Sum).Sum -ne [long]$wfsReport.skipped) {
    throw 'WFS 2.0 group accounting does not reconcile'
}

$wmtsLog = Get-RegularFile (Join-Path $candidateRoot 'ets-wmts10\runner.log.sanitized.txt') `
    8MB 'WMTS 1.0 sanitized log'
$wmtsText = Get-Content -LiteralPath $wmtsLog.FullName -Raw -Encoding UTF8
$skipMatches = @([regex]::Matches($wmtsText,
        '(?m)^[ \t]*Test (?<test>wmts:[^\r\n]+) Skipped - Prerequisites not satisfied[ \t]*\r?$'))
$capabilitiesSkip = @($skipMatches | Where-Object {
        $_.Groups['test'].Value -like 'wmts:Server.KVP.GET.GetCapabilities.*'
    }).Count
$tileSkip = @($skipMatches | Where-Object {
        $_.Groups['test'].Value -like 'wmts:Server.KVP.GET.GetTile.*'
    }).Count
if ($skipMatches.Count -ne [long]$wmtsReport.skipped -or
    $capabilitiesSkip -ne [long]$wmtsPolicy[0].skip_categories[0].count -or
    $tileSkip -ne [long]$wmtsPolicy[0].skip_categories[1].count) {
    throw 'WMTS 1.0 skip disposition differs from policy'
}

$evidence = [ordered]@{
    schema_version = 1
    status = 'pass'
    release_eligible = $false
    profile_id = [string]$policy.profile_id
    source_commit = [string]$manifest.source_commit
    candidate_binary_sha256 = [string]$manifest.candidate_binary_sha256
    candidate_set_manifest_sha256 = 'sha256:' +
        (Get-FileHash -LiteralPath $manifestItem.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    suites = @(
        [ordered]@{
            suite_id = 'ets-wfs20'
            total = [long]$wfsReport.total
            passed = [long]$wfsReport.passed
            skipped = [long]$wfsReport.skipped
            groups = @($wfsPolicy[0].groups)
        },
        [ordered]@{
            suite_id = 'ets-wmts10'
            total = [long]$wmtsReport.total
            passed = [long]$wmtsReport.passed
            skipped = [long]$wmtsReport.skipped
            skip_categories = @($wmtsPolicy[0].skip_categories)
        }
    )
}
$resolvedOutput = [IO.Path]::GetFullPath($OutputPath)
if (Test-Path -LiteralPath $resolvedOutput) { throw 'applicability evidence output already exists' }
$parent = Get-Item -LiteralPath ([IO.Path]::GetDirectoryName($resolvedOutput)) -Force
if (-not $parent.PSIsContainer -or $null -ne $parent.LinkType) {
    throw 'applicability evidence output parent is invalid'
}
$json = (($evidence | ConvertTo-Json -Depth 20) -replace "`r", '') + "`n"
$bytes = [Text.Encoding]::UTF8.GetBytes($json)
$stream = [IO.File]::Open($resolvedOutput, [IO.FileMode]::CreateNew,
    [IO.FileAccess]::Write, [IO.FileShare]::None)
try {
    $stream.Write($bytes, 0, $bytes.Length)
    $stream.Flush($true)
} finally {
    $stream.Dispose()
    [Array]::Clear($bytes, 0, $bytes.Length)
}
Write-Output 'OGC_CITE_APPLICABILITY_SUITE_COUNT=2'
Write-Output 'OGC_CITE_APPLICABILITY_SKIP_COUNT=539'
Write-Output 'OGC_CITE_APPLICABILITY_GATE=PASS'
