param(
    [string]$RequestManifest = (Join-Path $PSScriptRoot '..\tests\fixtures\requests\core-baseline.json'),
    [string]$FixtureRoot = (Join-Path $PSScriptRoot '..\tests\fixtures\reference'),
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
$manifest = Get-Content -LiteralPath $RequestManifest -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 32
$errors = [Collections.Generic.List[string]]::new()
$secretValues = [Collections.Generic.List[string]]::new()
foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
    if ($line -match '^\s*(GEOSERVER_SOURCE|RUST_PROJECT|REFERENCE_URL|GEOSERVER_DATA_DIR|POSTGIS_URL)\s*=\s*(.*)$') {
        $value = $Matches[2].Trim().Trim('"').Trim("'")
        if (-not [string]::IsNullOrWhiteSpace($value)) { $secretValues.Add($value) }
    }
}
foreach ($request in $manifest.requests) {
    $directory = Join-Path $FixtureRoot $request.id
    $metadataPath = Join-Path $directory 'metadata.json'
    $bodyPath = Join-Path $directory 'body.normalized'
    if (-not (Test-Path -LiteralPath $metadataPath) -or -not (Test-Path -LiteralPath $bodyPath)) {
        $errors.Add("$($request.id): fixture files missing")
        continue
    }
    $metadata = Get-Content -LiteralPath $metadataPath -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
    if ($metadata.request_id -ne $request.id -or $metadata.feature_id -ne $request.feature_id) { $errors.Add("$($request.id): metadata identity mismatch") }
    if ($metadata.method -ne $request.method) { $errors.Add("$($request.id): metadata method mismatch") }
    if ($request.method -eq 'POST') {
        if ($metadata.request_body -ne '${BODY_IN_MANIFEST}') { $errors.Add("$($request.id): POST body marker missing") }
        if ($metadata.request_content_type -ne $request.request_content_type) { $errors.Add("$($request.id): POST content type mismatch") }
    } elseif ($null -ne $metadata.request_body -or $null -ne $metadata.request_content_type) {
        $errors.Add("$($request.id): unexpected GET body metadata")
    }
    $actualHash = (Get-FileHash -LiteralPath $bodyPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($metadata.body_sha256 -ne $actualHash) { $errors.Add("$($request.id): body hash mismatch") }
    if ($metadata.status -lt 100 -or $metadata.status -gt 599) { $errors.Add("$($request.id): invalid status") }
    if ($request.body_kind -eq 'xml') {
        try {
            [xml]$xml = Get-Content -LiteralPath $bodyPath -Raw -Encoding UTF8
            $rootName = $xml.DocumentElement.LocalName
            if ($request.expected_kind -eq 'success' -and $request.query.REQUEST -eq 'GetCapabilities' -and $rootName -notmatch 'Capabilities') { $errors.Add("$($request.id): expected capabilities XML") }
            if ($request.expected_kind -eq 'success' -and $rootName -match 'Exception|ServiceException') { $errors.Add("$($request.id): unexpected exception XML") }
            if ($request.expected_kind -eq 'error' -and $rootName -notmatch 'Exception|ServiceException') { $errors.Add("$($request.id): expected exception XML") }
        } catch { $errors.Add("$($request.id): invalid XML") }
    }
    $combined = Get-Content -LiteralPath $metadataPath -Raw -Encoding UTF8
    if ($request.body_kind -ne 'image') { $combined += Get-Content -LiteralPath $bodyPath -Raw -Encoding UTF8 }
    foreach ($secret in $secretValues) { if ($combined.Contains($secret)) { $errors.Add("$($request.id): sensitive environment value found") } }
    if ($request.body_kind -eq 'image') {
        $bytes = [IO.File]::ReadAllBytes($bodyPath)
        $contentType = [string]$metadata.content_type
        $isPng = $bytes.Length -ge 8 -and $bytes[0] -eq 0x89 -and $bytes[1] -eq 0x50 -and $bytes[2] -eq 0x4e -and $bytes[3] -eq 0x47
        $isJpeg = $bytes.Length -ge 4 -and $bytes[0] -eq 0xff -and $bytes[1] -eq 0xd8 -and $bytes[-2] -eq 0xff -and $bytes[-1] -eq 0xd9
        if ($contentType -match 'image/png' -and -not $isPng) { $errors.Add("$($request.id): invalid PNG signature") }
        if ($contentType -match 'image/jpeg' -and -not $isJpeg) { $errors.Add("$($request.id): invalid JPEG signature") }
        if ($contentType -notmatch 'image/(png|jpeg)') { $errors.Add("$($request.id): unexpected image content type") }
    }
}
if ($errors.Count -gt 0) { $errors | ForEach-Object { Write-Error $_ }; exit 1 }
Write-Output "FIXTURE_COUNT=$($manifest.requests.Count)"
Write-Output 'FIXTURES_VALID=True'
$global:LASTEXITCODE = 0
