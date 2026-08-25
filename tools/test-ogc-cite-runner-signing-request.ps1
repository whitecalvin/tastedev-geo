param()
$ErrorActionPreference='Stop'
$runner=Join-Path $PSScriptRoot 'prepare-ogc-cite-runner-signing-request.ps1'
$source=Get-Content -Raw -LiteralPath $runner -Encoding UTF8
foreach($required in @(
    "status='awaiting_signature'","release_eligible=`$false",'signature_required=$true',
    'candidate_runtime_image_digest','runtime_archive_digest','runner_environment_digest',
    'execution-statement.json','suite_policy_sha256','report_count=7',
    'candidate-set manifest is not signing eligible','suite execution binding is invalid'
)) { if (-not $source.Contains($required,[StringComparison]::Ordinal)) { throw "signing-request invariant missing: $required" } }
if ($source -match 'signature_verification=.verified.|release_eligible=.true.') {
    throw 'signing-request preparer fabricates release or verification state'
}
$result=(& $runner -SelfTest 2>&1|Out-String)
if ($LASTEXITCODE -ne 0 -or
    $result -notmatch 'OGC_CITE_RUNNER_SIGNING_REQUEST_CREATE_NEW_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_RUNNER_SIGNING_REQUEST_PATH_SELF_TEST=PASS' -or
    $result -notmatch 'OGC_CITE_RUNNER_SIGNING_REQUEST_SELF_TEST=PASS') {
    throw 'signing-request preparer self-test failed'
}
Write-Output 'OGC_CITE_RUNNER_SIGNING_REQUEST_POLICY_GATE=PASS'
$global:LASTEXITCODE=0
