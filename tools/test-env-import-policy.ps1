$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')

$expected = [ordered]@{
    'tools\analyze-active-catalog.ps1' = @('GEOSERVER_DATA_DIR', 'POSTGIS_URL')
    'tools\capture-candidate.ps1' = @(
        'GEOSERVER_DATA_DIR',
        'POSTGIS_URL',
        'TASTEGEO_DIFF_READER_TOKEN',
        'TASTEGEO_DIFF_ADMIN_TOKEN'
    )
    'tools\test-data-dir-rehearsal.ps1' = @('GEOSERVER_DATA_DIR', 'POSTGIS_URL')
}

$genericImporters = @()
foreach ($file in Get-ChildItem -LiteralPath (Join-Path $root 'tools') -Filter '*.ps1' -File) {
    $body = Get-Content -LiteralPath $file.FullName -Raw -Encoding UTF8
    if ($body.Contains('([A-Z][A-Z0-9_]*)') -and
        $body.Contains("SetEnvironmentVariable(`$name, `$value, 'Process')")) {
        $genericImporters += [IO.Path]::GetRelativePath($root, $file.FullName)
    }
}

$expectedNames = @($expected.Keys | Sort-Object)
$actualNames = @($genericImporters | Sort-Object)
if ([string]::Join("`n", $expectedNames) -ne [string]::Join("`n", $actualNames)) {
    throw 'generic environment importer inventory changed without an explicit policy review'
}

foreach ($relativePath in $expected.Keys) {
    $body = Get-Content -LiteralPath (Join-Path $root $relativePath) -Raw -Encoding UTF8
    if (-not $body.Contains('if ($name -notin $allowedVariables) { continue }')) {
        throw "environment importer does not enforce its allowlist: $relativePath"
    }
    $match = [Regex]::Match(
        $body,
        '(?s)\$allowedVariables\s*=\s*@\((?<values>.*?)\)'
    )
    if (-not $match.Success) {
        throw "environment importer allowlist is missing: $relativePath"
    }
    $actualVariables = @(
        [Regex]::Matches($match.Groups['values'].Value, "'([A-Z][A-Z0-9_]*)'") |
            ForEach-Object { $_.Groups[1].Value }
    )
    $expectedVariables = @($expected[$relativePath])
    if ([string]::Join("`n", $expectedVariables) -ne [string]::Join("`n", $actualVariables)) {
        throw "environment importer allowlist changed without an explicit policy review: $relativePath"
    }
}

$ownedCandidateScripts = @(
    'tools\capture-candidate.ps1'
    'tools\test-durable-state-recovery.ps1'
    'tools\test-endurance-instrumentation.ps1'
    'tools\test-endurance.ps1'
    'tools\test-performance-smoke.ps1'
    'tools\test-process-restart-recovery.ps1'
    'tools\test-reload-performance-smoke.ps1'
    'tools\test-reload-under-load.ps1'
    'tools\test-shadow-canary-rollback.ps1'
    'tools\test-tile-cache-corruption-recovery.ps1'
    'tools\test-tile-cache-eviction.ps1'
)
foreach ($relativePath in $ownedCandidateScripts) {
    $body = Get-Content -LiteralPath (Join-Path $root $relativePath) -Raw -Encoding UTF8
    if (-not $body.Contains(". (Join-Path `$PSScriptRoot 'owned-candidate-environment.ps1')") -or
        -not $body.Contains('Reset-OwnedCandidateEnvironment $start')) {
        throw "owned candidate does not reset inherited candidate configuration: $relativePath"
    }
}

$probe = [Diagnostics.ProcessStartInfo]::new()
$probe.Environment['GEOSERVER_RS_POLICY_PROBE'] = 'discard'
$probe.Environment['Geoserver_Rs_Mixed_Case_Probe'] = 'discard'
$probe.Environment['GEOSERVER_DATA_DIR_POLICY_PROBE'] = 'preserve'
Reset-OwnedCandidateEnvironment $probe
if (@($probe.Environment.Keys | Where-Object { $_.StartsWith('GEOSERVER_RS_', [StringComparison]::OrdinalIgnoreCase) }).Count -ne 0) {
    throw 'owned candidate reset retained candidate configuration'
}
if ($probe.Environment['GEOSERVER_DATA_DIR_POLICY_PROBE'] -ne 'preserve') {
    throw 'owned candidate reset removed a non-candidate setting'
}

Write-Output "ENV_IMPORT_POLICY_COUNT=$($expected.Count)"
Write-Output "OWNED_CANDIDATE_ENV_POLICY_COUNT=$($ownedCandidateScripts.Count)"
Write-Output 'ENV_IMPORT_POLICY_GATE=PASS'
