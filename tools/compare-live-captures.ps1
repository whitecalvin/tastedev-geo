param(
    [string]$RequestManifest = (Join-Path $PSScriptRoot '..\tests\fixtures\requests\core-baseline.json'),
    [string]$ReferenceRoot = (Join-Path $PSScriptRoot '..\tests\fixtures\reference'),
    [string]$CandidateRoot = (Join-Path $PSScriptRoot '..\target\live-differential\candidate'),
    [string]$ReportPath = (Join-Path $PSScriptRoot '..\target\live-differential\report.json'),
    [switch]$RequireExact
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$manifest = Get-Content -LiteralPath $RequestManifest -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 32
if ($manifest.schema_version -ne 1) { throw 'unsupported request manifest schema' }

function Get-MediaType([string]$Value) {
    if ([string]::IsNullOrWhiteSpace($Value)) { return '' }
    return $Value.Split(';')[0].Trim().ToLowerInvariant()
}

$rows = [Collections.Generic.List[object]]::new()
foreach ($request in $manifest.requests) {
    $referenceDirectory = Join-Path $ReferenceRoot $request.id
    $candidateDirectory = Join-Path $CandidateRoot $request.id
    $referenceMetadata = Get-Content -LiteralPath (Join-Path $referenceDirectory 'metadata.json') -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
    $candidateMetadata = Get-Content -LiteralPath (Join-Path $candidateDirectory 'metadata.json') -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
    $statusEqual = [int]$referenceMetadata.status -eq [int]$candidateMetadata.status
    $contentTypeEqual = (Get-MediaType $referenceMetadata.content_type) -eq (Get-MediaType $candidateMetadata.content_type)
    $bodyEqual = $false
    $comparator = 'exact-hash'
    $referenceStatus = [int]$referenceMetadata.status
    $candidateStatus = [int]$candidateMetadata.status
    $bothAuthErrors = $request.expected_kind -eq 'success-or-auth-error' -and
        $referenceStatus -in @(401,403) -and $candidateStatus -in @(401,403)
    if ($bothAuthErrors) {
        # Container-generated HTML/plain-text bodies are not the REST auth contract.
        # Status remains exact and Content-Type remains a separately visible difference.
        $comparator = 'auth-status'
        $bodyEqual = $statusEqual
    } elseif ($request.body_kind -in @('xml','json','geojson')) {
        $comparator = if ($request.body_kind -eq 'json') {
            'json'
        } elseif ($request.body_kind -eq 'geojson') {
            'geojson'
        } elseif ($request.expected_kind -eq 'error') {
            'ogc-exception'
        } else {
            'xml'
        }
        $arguments = @(
            'run','--manifest-path',(Join-Path $root 'Cargo.toml'),'--quiet','-p','tastegeo-compat-tests','--bin','tastegeo-compat-tests','--',
            '--kind',$comparator,
            '--reference',(Join-Path $referenceDirectory 'body.normalized'),
            '--candidate',(Join-Path $candidateDirectory 'body.normalized')
        )
        $comparisonOutput = & cargo @arguments 2>$null
        $bodyEqual = $LASTEXITCODE -eq 0
    } else {
        $bodyEqual = $referenceMetadata.body_sha256 -eq $candidateMetadata.body_sha256
    }
    $rows.Add([ordered]@{
        request_id = [string]$request.id
        feature_id = [string]$request.feature_id
        status_equal = $statusEqual
        content_type_equal = $contentTypeEqual
        body_equal = $bodyEqual
        comparator = $comparator
    })
}

$report = [ordered]@{
    schema_version = 1
    request_count = $rows.Count
    status_equal_count = @($rows | Where-Object status_equal).Count
    content_type_equal_count = @($rows | Where-Object content_type_equal).Count
    body_equal_count = @($rows | Where-Object body_equal).Count
    rows = $rows
}
$reportDirectory = Split-Path -Parent $ReportPath
New-Item -ItemType Directory -Path $reportDirectory -Force | Out-Null
$report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $ReportPath -Encoding utf8
Write-Output "LIVE_REQUEST_COUNT=$($report.request_count)"
Write-Output "LIVE_STATUS_EQUAL=$($report.status_equal_count)"
Write-Output "LIVE_CONTENT_TYPE_EQUAL=$($report.content_type_equal_count)"
Write-Output "LIVE_BODY_EQUAL=$($report.body_equal_count)"
foreach ($row in $rows | Where-Object { -not $_.status_equal -or -not $_.content_type_equal -or -not $_.body_equal }) {
    Write-Output "LIVE_DIFFERENCE ID=$($row.request_id) STATUS=$($row.status_equal) CONTENT_TYPE=$($row.content_type_equal) BODY=$($row.body_equal)"
}
$exact = $report.status_equal_count -eq $report.request_count -and
    $report.content_type_equal_count -eq $report.request_count -and
    $report.body_equal_count -eq $report.request_count
Write-Output "LIVE_COMPARISON_GATE=$(if ($exact) { 'PASS' } else { 'HOLD' })"
if ($RequireExact -and -not $exact) { throw 'live comparison is not exact' }
$global:LASTEXITCODE = 0
