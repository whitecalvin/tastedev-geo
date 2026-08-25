$ErrorActionPreference = 'Stop'
$finalizer = Join-Path $PSScriptRoot 'finalize-ogc-cite-signed-evidence.ps1'
if (-not (Test-Path -LiteralPath $finalizer -PathType Leaf)) {
    throw 'OGC signed-evidence finalizer is missing'
}
$source = Get-Content -LiteralPath $finalizer -Raw
foreach ($contract in @(
        'verify-ogc-cite-runner-signature.ps1', 'test-ogc-cite-evidence.ps1',
        "status -cne 'awaiting_signature'", '[bool]$request.release_eligible',
        '-not [bool]$request.signature_required', '[IO.Directory]::Move($staging, $output)',
        'OGC_CITE_SIGNED_EVIDENCE_GATE=PASS')) {
    if (-not $source.Contains($contract, [StringComparison]::Ordinal)) {
        throw 'OGC signed-evidence finalizer lost a fail-closed contract'
    }
}
if ($source -match '(?m)^\s*Copy-Item\b' -or
    $source -match '(?m)^\s*Move-Item\b') {
    throw 'OGC signed-evidence finalizer uses an unverified copy or move primitive'
}
$output = (& $finalizer -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $output -notmatch 'OGC_CITE_SIGNED_EVIDENCE_UNSIGNED_REJECTION_SELF_TEST=PASS' -or
    $output -notmatch 'OGC_CITE_SIGNED_EVIDENCE_CREATE_NEW_SELF_TEST=PASS' -or
    $output -notmatch 'OGC_CITE_SIGNED_EVIDENCE_SELF_TEST=PASS') {
    throw 'OGC signed-evidence finalizer self-test failed'
}
Write-Output 'OGC_CITE_SIGNED_EVIDENCE_FINALIZER_POLICY_GATE=PASS'
