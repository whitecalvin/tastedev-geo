$ErrorActionPreference = 'Stop'

$preparer = Join-Path $PSScriptRoot 'prepare-production-release-inputs.ps1'
if (-not (Test-Path -LiteralPath $preparer -PathType Leaf)) {
    throw 'production release input preparer is missing'
}
$verifier = Join-Path $PSScriptRoot 'test-production-release-handoff-integrity.ps1'
if (-not (Test-Path -LiteralPath $verifier -PathType Leaf)) {
    throw 'production release handoff integrity verifier is missing'
}

$output = (& $preparer -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $output -notmatch '(?m)^PRODUCTION_RELEASE_INPUT_PREPARER_FILE_COUNT=7\r?$' -or
    $output -notmatch '(?m)^PRODUCTION_RELEASE_HANDOFF_MUTATION_SELF_TEST=PASS\r?$' -or
    $output -notmatch '(?m)^PRODUCTION_RELEASE_HANDOFF_DUPLICATE_KEY_SELF_TEST=PASS\r?$' -or
    $output -notmatch '(?m)^PRODUCTION_RELEASE_HANDOFF_INVENTORY_SELF_TEST=PASS\r?$' -or
    $output -notmatch '(?m)^PRODUCTION_RELEASE_HANDOFF_IDENTITY_SELF_TEST=PASS\r?$' -or
    $output -notmatch '(?m)^PRODUCTION_RELEASE_HANDOFF_OGC_STATEMENT_SELF_TEST=PASS\r?$' -or
    $output -notmatch '(?m)^PRODUCTION_RELEASE_HANDOFF_OGC_SUITE_POLICY_SELF_TEST=PASS\r?$' -or
    $output -notmatch '(?m)^PRODUCTION_RELEASE_HANDOFF_PUBLIC_OVERWRITE_SELF_TEST=PASS\r?$' -or
    $output -notmatch '(?m)^PRODUCTION_RELEASE_INPUT_PREPARER_SELF_TEST=PASS\r?$') {
    throw 'production release input preparer self-test failed'
}

Write-Output 'PRODUCTION_RELEASE_INPUT_PREPARER_POLICY_GATE=PASS'
