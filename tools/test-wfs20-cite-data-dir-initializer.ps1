$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$initializer = Join-Path $PSScriptRoot 'initialize-wfs20-cite-data-dir.ps1'
$text = Get-Content -LiteralPath $initializer -Raw -Encoding UTF8
foreach ($required in @(
        'Get-ChildItem -LiteralPath $sourceItem.FullName -Force',
        'Copy-Item -LiteralPath $child.FullName',
        'DestinationDirectory must be empty',
        'Copied WFS data directory does not match its source',
        'DestinationDirectory must be confined to the repository runtime root',
        "`$profileBinding.FileCount -ne (`$result.FileCount + 1)",
        "Get-TreeDigest `$expected `$dimensionRelativePath",
        "`$copiedTreeAfterMaterialization.Digest -cne `$result.Digest"
    )) {
    if (-not $text.Contains($required, [StringComparison]::Ordinal)) {
        throw 'WFS data initializer contract is incomplete'
    }
}
if ($text -match 'Join-Path\s+\$SourceDirectory\s+[''"]\*[''"]') {
    throw 'WFS data initializer contains the rejected wildcard construction'
}

$output = & pwsh -NoProfile -File $initializer -SelfTest 2>&1 | Out-String
if ($LASTEXITCODE -ne 0 -or $output -notmatch '"digest_binding"\s*:\s*"PASS"' -or
    $output -notmatch '"repeat_copy_rejected"\s*:\s*true' -or
    $output -notmatch '"attempt_started"\s*:\s*false') {
    throw 'WFS data initializer self-test failed'
}

Write-Output 'WFS20_CITE_DATA_DIR_INITIALIZER_TEST=PASS'
