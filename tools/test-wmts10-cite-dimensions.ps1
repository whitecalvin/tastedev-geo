$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$tool = Join-Path $PSScriptRoot 'materialize-wmts10-cite-dimensions.ps1'
$result = & pwsh -NoProfile -File $tool -SelfTest
if ($LASTEXITCODE -ne 0 -or
    @($result | Where-Object {
            $_ -ceq 'WMTS10_CITE_DIMENSION_MATERIALIZER=PASS'
        }).Count -ne 1 -or
    @($result | Where-Object {
            $_ -ceq 'WMTS10_CITE_DIMENSION_COUNT=2'
        }).Count -ne 1) {
    throw 'WMTS dimension materializer self-test failed'
}
Write-Output 'WMTS10_CITE_DIMENSION_STATIC_TEST=PASS'
