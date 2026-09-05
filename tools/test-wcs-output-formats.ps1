param(
    [string]$RequestManifest = (Join-Path $PSScriptRoot '..\tests\fixtures\requests\wcs-output-format-probe.json'),
    [string]$ReferenceRoot = (Join-Path $PSScriptRoot '..\target\reference-probes\wcs-output-formats-grid-size-single'),
    [ValidateRange(1024, 65535)][int]$Port = 18095
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$candidateRoot = Join-Path $root ("target\live-differential\wcs-output-candidate-{0}" -f $PID)

& (Join-Path $PSScriptRoot 'capture-candidate.ps1') `
    -RequestManifest $RequestManifest `
    -OutputRoot $candidateRoot `
    -Port $Port
if ($LASTEXITCODE -ne 0) { throw 'WCS output-format candidate capture failed' }

$success = @{
    'wcs-rgb-gml' = 'application/gml+xml'
    'wcs-rgb-text' = 'text/plain'
    'wcs-scalar-gml' = 'application/gml+xml'
    'wcs-scalar-text' = 'text/plain'
}

foreach ($entry in $success.GetEnumerator()) {
    $referencePath = Join-Path (Join-Path $ReferenceRoot $entry.Key) 'metadata.json'
    $candidatePath = Join-Path (Join-Path $candidateRoot $entry.Key) 'metadata.json'
    if (-not (Test-Path -LiteralPath $referencePath -PathType Leaf)) {
        throw "reference metadata is missing for request id $($entry.Key)"
    }
    $reference = Get-Content -LiteralPath $referencePath -Raw -Encoding UTF8 | ConvertFrom-Json
    $candidate = Get-Content -LiteralPath $candidatePath -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($reference.status -ne 200 -or $candidate.status -ne 200) {
        throw "successful WCS output status differs for request id $($entry.Key)"
    }
    if ($reference.content_type -ne $entry.Value -or $candidate.content_type -ne $entry.Value) {
        throw "successful WCS output media type differs for request id $($entry.Key)"
    }

    $body = Get-Content -LiteralPath (Join-Path (Join-Path $candidateRoot $entry.Key) 'body.normalized') -Raw -Encoding UTF8
    if ($entry.Value -eq 'application/gml+xml') {
        foreach ($token in @('RectifiedGridCoverage', 'GridEnvelope', '<gml:high>7 7</gml:high>', '<tupleList>')) {
            if (-not $body.Contains($token)) { throw "WCS GML structure is missing $token for request id $($entry.Key)" }
        }
    } else {
        foreach ($token in @('Grid bounds:', 'Grid CRS:', 'Grid range: [0..7, 0..7]', 'Grid to world:', 'Contents:', 'Band 0')) {
            if (-not $body.Contains($token)) { throw "WCS text structure is missing $token for request id $($entry.Key)" }
        }
    }
}

$sampleParity = $true
foreach ($id in @('wcs-rgb-text', 'wcs-scalar-text')) {
    $referenceBody = Get-Content -LiteralPath (Join-Path (Join-Path $ReferenceRoot $id) 'body.normalized') -Raw -Encoding UTF8
    $candidateBody = Get-Content -LiteralPath (Join-Path (Join-Path $candidateRoot $id) 'body.normalized') -Raw -Encoding UTF8
    $referenceSamples = (($referenceBody -split 'Contents:', 2)[1] -split '\r?\n' |
        Where-Object { $_ -match '^\s*-?(?:\d|\.)(?:[-+\.\deE]*\s*)+$' } |
        ForEach-Object { $_.Trim() }) -join "`n"
    $candidateSamples = (($candidateBody -split 'Contents:', 2)[1] -split '\r?\n' |
        Where-Object { $_ -match '^\s*-?(?:\d|\.)(?:[-+\.\deE]*\s*)+$' } |
        ForEach-Object { $_.Trim() }) -join "`n"
    if ($referenceSamples -ne $candidateSamples) { $sampleParity = $false }
}

Write-Output 'WCS_OUTPUT_FORMAT_GATE=PASS'
Write-Output "WCS_OUTPUT_FORMAT_SUCCESS_COUNT=$($success.Count)"
if ($sampleParity) {
    Write-Output 'WCS_FIXED_SIZE_SAMPLE_GATE=PASS'
} else {
    Write-Output 'WCS_FIXED_SIZE_SAMPLE_GATE=HOLD'
}
