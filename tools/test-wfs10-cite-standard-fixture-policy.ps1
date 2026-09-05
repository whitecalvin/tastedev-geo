param()

$ErrorActionPreference = 'Stop'
$validator = Join-Path $PSScriptRoot 'test-wfs10-cite-standard-fixture.ps1'
if (-not (Test-Path -LiteralPath $validator -PathType Leaf)) {
    throw 'WFS 1.0 CITE standard fixture validator is missing'
}
$result = (& $validator -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $result -notmatch 'WFS10_CITE_FIXTURE_SOURCE_SELF_TEST=PASS' -or
    $result -notmatch 'WFS10_CITE_FIXTURE_TRUNCATION_SELF_TEST=PASS' -or
    $result -notmatch 'WFS10_CITE_FIXTURE_VALIDATOR_SELF_TEST=PASS') {
    throw 'WFS 1.0 CITE standard fixture validator self-test failed'
}
Write-Output 'WFS10_CITE_STANDARD_FIXTURE_POLICY_GATE=PASS'
$global:LASTEXITCODE = 0
