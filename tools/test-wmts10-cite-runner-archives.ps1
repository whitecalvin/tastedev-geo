$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$tool = Join-Path $PSScriptRoot 'materialize-wmts10-cite-runner-archives.ps1'
$policy = Join-Path (Split-Path -Parent $PSScriptRoot) `
    'docs\ogc-cite-wmts10-runner-artifact-policy.json'

$result = & pwsh -NoProfile -File $tool -SelfTest
if ($LASTEXITCODE -ne 0 -or
    @($result | Where-Object { $_ -ceq 'WMTS10_CITE_RUNNER_ARTIFACT_POLICY=PASS' }).Count -ne 1) {
    throw 'WMTS runner artifact materializer self-test failed'
}
$contract = Get-Content -LiteralPath $policy -Raw -Encoding UTF8 | ConvertFrom-Json
if (@($contract.artifacts).Count -ne 5 -or
    @($contract.artifacts | Where-Object sha256 -NotMatch '^[0-9a-f]{64}$').Count -ne 0) {
    throw 'WMTS runner artifact policy regression failed'
}

Write-Output 'WMTS10_CITE_RUNNER_ARTIFACT_STATIC_TEST=PASS'
