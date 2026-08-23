param()

$ErrorActionPreference = 'Stop'
$runner = Join-Path $PSScriptRoot 'run-ogc-cite-candidate-set.ps1'
if (-not (Test-Path -LiteralPath $runner -PathType Leaf)) {
    throw 'OGC CITE candidate-set runner is missing'
}

$source = Get-Content -LiteralPath $runner -Raw
foreach ($requiredFragment in @(
        "'ogc-cite-candidate-suite-' + [guid]::NewGuid().ToString('N')",
        "'-OutputDirectory', `$consoleOutput",
        '[IO.Directory]::Move($consoleOutput, $SuiteOutput)',
        'OGC_CITE_CANDIDATE_SET_ZERO_PREFIX_SELF_TEST=PASS'
    )) {
    if (-not $source.Contains($requiredFragment, [StringComparison]::Ordinal)) {
        throw 'OGC CITE candidate-set direct-child staging policy is incomplete'
    }
}

$result = (& $runner -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_CARDINALITY_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_MUTATION_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_MANIFEST_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_ZERO_PREFIX_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_FAILURE_PRESERVATION_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_CANDIDATE_SET_SELF_TEST=PASS') {
    throw 'OGC CITE candidate-set runner self-test failed'
}

Write-Output 'OGC_CITE_CANDIDATE_SET_POLICY_GATE=PASS'
$global:LASTEXITCODE = 0
