$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$template = Join-Path $rust 'docs\release.env.example'
if (-not (Test-Path -LiteralPath $template -PathType Leaf)) {
    throw 'release environment template is missing'
}
$item = Get-Item -LiteralPath $template -Force
if ($item.LinkType -or $item.Length -le 0 -or $item.Length -gt 64KB) {
    throw 'release environment template is invalid'
}

$expected = @(
    'GEOSERVER_DATA_DIR'
    'POSTGIS_URL'
    'REFERENCE_ADMIN_AUTHORIZATION'
    'REFERENCE_READER_AUTHORIZATION'
    'REFERENCE_URL'
    'TARGET_VERSION'
    'TASTEGEO_COMPONENT_SSH_PRINCIPAL'
    'TASTEGEO_COMPONENT_SSH_PUBLIC_KEY_PATH'
    'TASTEGEO_DIFF_ADMIN_TOKEN'
    'TASTEGEO_DIFF_READER_TOKEN'
    'TASTEGEO_OGC_CITE_SSH_PRINCIPAL'
    'TASTEGEO_OGC_CITE_SSH_PUBLIC_KEY_PATH'
) | Sort-Object
$text = Get-Content -LiteralPath $template -Raw -Encoding UTF8
$observed = [Collections.Generic.List[string]]::new()
foreach ($line in $text -split "`r?`n") {
    if ([string]::IsNullOrWhiteSpace($line) -or $line -match '^\s*#') { continue }
    if ($line -notmatch '^([A-Z][A-Z0-9_]*)=$') {
        throw 'release environment template contains a value or malformed assignment'
    }
    $observed.Add($Matches[1])
}
$actual = @($observed | Sort-Object)
if (($expected -join "`n") -cne ($actual -join "`n")) {
    throw 'release environment template name set is incomplete or duplicated'
}

Write-Output "RELEASE_ENVIRONMENT_TEMPLATE_NAME_COUNT=$($actual.Count)"
Write-Output 'RELEASE_ENVIRONMENT_TEMPLATE_GATE=PASS'
