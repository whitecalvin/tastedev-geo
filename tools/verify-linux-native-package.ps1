param(
    [Parameter(Mandatory)] [string]$PackageDirectory,
    [string]$ExpectedSourceRevision
)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath($PackageDirectory)
if (-not (Test-Path -LiteralPath $root -PathType Container)) { throw 'package directory is unavailable' }
$rootItem = Get-Item -LiteralPath $root -Force
if ($rootItem.LinkType -or ($rootItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
    throw 'package directory must not be a link'
}
$manifestPath = Join-Path $root 'native-package-manifest.json'
if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) { throw 'manifest is unavailable' }
$manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 100
if ($manifest.schema_version -ne 1 -or $manifest.product -cne 'TasteGeo' -or
    $manifest.profile -cne 'native-linux-x86_64-preview-v1' -or $manifest.decision -cne 'pass' -or
    $manifest.release_eligible -ne $false -or $manifest.cargo_locked -ne $true -or
    $manifest.all_features -ne $true -or $manifest.rust_target -cne 'x86_64-unknown-linux-gnu' -or
    $manifest.application_input_equivalence -ne $true -or
    [string]$manifest.source_commit -notmatch '^[0-9a-f]{40}$' -or
    [string]$manifest.binary_source_commit -notmatch '^[0-9a-f]{40}$') {
    throw 'manifest contract is invalid'
}
if ($ExpectedSourceRevision -and -not ([string]$manifest.source_commit).StartsWith(
        $ExpectedSourceRevision, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'manifest source revision does not match the expected revision'
}
$records = @($manifest.files)
if ($records.Count -lt 10 -or $records.Count -gt 32) { throw 'manifest file cardinality is invalid' }
$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$prefix = $root.TrimEnd('\','/') + [IO.Path]::DirectorySeparatorChar
foreach ($record in $records) {
    $relative = [string]$record.path
    if ([string]::IsNullOrWhiteSpace($relative) -or -not $seen.Add($relative) -or
        [string]$record.sha256 -notmatch '^[0-9a-f]{64}$' -or [int64]$record.size_bytes -le 0) {
        throw 'manifest file record is invalid'
    }
    $candidate = [IO.Path]::GetFullPath((Join-Path $root $relative))
    if (-not $candidate.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'manifest path escapes package root'
    }
    $item = Get-Item -LiteralPath $candidate -Force
    if ($item.LinkType -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -ne [int64]$record.size_bytes -or
        (Get-FileHash -LiteralPath $candidate -Algorithm SHA256).Hash.ToLowerInvariant() -cne [string]$record.sha256) {
        throw 'manifest payload binding is invalid'
    }
}
foreach ($required in @('Cargo.lock','LICENSE.md','THIRD_PARTY_NOTICES.md','bin/tastegeo-server',
        'config/native-config.example.json','dependency-inventory.json','docs/native-deployment.md',
        'packaging/tastegeo.service','provenance/binary-provenance.json','sbom.cdx.json',
        'tools/verify-linux-native-package.ps1')) {
    if (-not $seen.Contains($required)) { throw "required Linux package file is missing: $required" }
}
$binaryPath = Join-Path $root 'bin\tastegeo-server'
$magic = Get-Content -LiteralPath $binaryPath -AsByteStream -TotalCount 4
if ($magic.Count -ne 4 -or $magic[0] -ne 0x7f -or $magic[1] -ne 0x45 -or
    $magic[2] -ne 0x4c -or $magic[3] -ne 0x46) { throw 'binary is not ELF' }
$provenance = Get-Content -LiteralPath (Join-Path $root 'provenance\binary-provenance.json') -Raw |
    ConvertFrom-Json -Depth 30
$binaryDigest = (Get-FileHash -LiteralPath $binaryPath -Algorithm SHA256).Hash.ToLowerInvariant()
if ([string]$provenance.source_commit -cne [string]$manifest.binary_source_commit -or
    [string]$provenance.candidate_sha256 -cne $binaryDigest) { throw 'binary provenance changed' }
$sbom = Get-Content -LiteralPath (Join-Path $root 'sbom.cdx.json') -Raw | ConvertFrom-Json -Depth 100
$sourceProperty = @($sbom.metadata.properties | Where-Object name -eq 'tastegeo:source-commit')
if ($sbom.bomFormat -cne 'CycloneDX' -or $sbom.specVersion -cne '1.6' -or
    @($sbom.components).Count -le 0 -or $sourceProperty.Count -ne 1 -or
    [string]$sourceProperty[0].value -cne [string]$manifest.source_commit) {
    throw 'CycloneDX SBOM binding is invalid'
}
Write-Output 'LINUX_NATIVE_PACKAGE_VERIFICATION=PASS'
Write-Output "LINUX_NATIVE_PACKAGE_FILE_COUNT=$($records.Count)"
Write-Output 'LINUX_NATIVE_PACKAGE_RELEASE_ELIGIBLE=false'
