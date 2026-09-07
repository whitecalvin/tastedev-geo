param(
    [Parameter(Mandatory)]
    [string]$PackageDirectory,
    [string]$ExpectedSourceRevision
)

$ErrorActionPreference = 'Stop'

function Get-BoundedRegularFile([string]$Path, [uint64]$Maximum, [string]$Label) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "$Label is unavailable" }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0 -or [uint64]$item.Length -gt $Maximum) {
        throw "$Label is not a bounded regular file"
    }
    return $item
}

$root = [IO.Path]::GetFullPath($PackageDirectory)
if (-not (Test-Path -LiteralPath $root -PathType Container)) { throw 'package directory is unavailable' }
$rootItem = Get-Item -LiteralPath $root -Force
if ($rootItem.LinkType -or
    ($rootItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
    throw 'package directory must not be a link'
}
$manifestItem = Get-BoundedRegularFile (Join-Path $root 'native-package-manifest.json') 4MB 'manifest'
$manifest = Get-Content -LiteralPath $manifestItem.FullName -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 50
if ($manifest.schema_version -ne 1 -or $manifest.product -ne 'TasteGeo' -or
    $manifest.profile -ne 'native-windows-v1' -or $manifest.decision -ne 'pass' -or
    $manifest.release_eligible -ne $false -or $manifest.cargo_locked -ne $true -or
    $manifest.all_features -ne $true -or $manifest.rust_target -ne 'x86_64-pc-windows-msvc' -or
    [string]$manifest.source_commit -notmatch '^[0-9a-f]{40}$' -or
    [string]$manifest.source_archive_sha256 -notmatch '^[0-9a-f]{64}$') {
    throw 'manifest contract is invalid'
}
if (-not [string]::IsNullOrWhiteSpace($ExpectedSourceRevision) -and
    -not ([string]$manifest.source_commit).StartsWith($ExpectedSourceRevision,
        [StringComparison]::OrdinalIgnoreCase)) {
    throw 'manifest source revision does not match the expected revision'
}

$runtimePath = Join-Path $root 'runtime-dependencies.json'
$runtime = Get-Content -LiteralPath $runtimePath -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 20
$runtimeRecords = @($runtime.dependencies)
if ($runtime.schema_version -ne 1 -or $runtime.rust_target -cne $manifest.rust_target -or
    $runtimeRecords.Count -gt 1) {
    throw 'Windows runtime dependency contract is invalid'
}
$expectedPaths = @(
    'Cargo.lock',
    'LICENSE.md',
    'THIRD_PARTY_NOTICES.md',
    'bin/tastegeo-server.exe',
    'config/native-config.example.json',
    'dependency-inventory.json',
    'docs/native-deployment.md',
    'runtime-dependencies.json',
    'sbom.cdx.json',
    'tools/install-windows-native-service.ps1',
    'tools/remove-windows-native-service.ps1',
    'tools/verify-windows-native-package.ps1'
)
if ($runtimeRecords.Count -eq 1) {
    if ($runtimeRecords[0].name -cne 'libunwind.dll' -or
        [string]$runtimeRecords[0].sha256 -notmatch '^[0-9a-f]{64}$') {
        throw 'Windows runtime dependency record is invalid'
    }
    $expectedPaths += 'bin/libunwind.dll'
}
$records = @($manifest.files)
if ($records.Count -ne $expectedPaths.Count) { throw 'manifest file cardinality is invalid' }
$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($record in $records) {
    $relative = [string]$record.path
    if ($relative -notin $expectedPaths -or -not $seen.Add($relative) -or
        [string]$record.sha256 -notmatch '^[0-9a-f]{64}$' -or
        [int64]$record.size_bytes -le 0) {
        throw 'manifest file record is invalid'
    }
    $candidate = [IO.Path]::GetFullPath((Join-Path $root $relative))
    $prefix = $root.TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
    if (-not $candidate.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'manifest path escapes the package root'
    }
    $item = Get-BoundedRegularFile $candidate 2GB 'manifest payload'
    if ($item.Length -ne [int64]$record.size_bytes -or
        (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -ne
            [string]$record.sha256) {
        throw 'manifest payload digest mismatch'
    }
}
if ($seen.Count -ne $expectedPaths.Count) { throw 'manifest file set is incomplete' }
$binary = Get-BoundedRegularFile (Join-Path $root 'bin\tastegeo-server.exe') 1GB 'binary'
$magic = Get-Content -LiteralPath $binary.FullName -AsByteStream -TotalCount 2
if ($magic.Count -ne 2 -or $magic[0] -ne 0x4d -or $magic[1] -ne 0x5a) {
    throw 'binary is not a Windows PE file'
}
if ($runtimeRecords.Count -eq 1 -and
    (Get-FileHash -LiteralPath (Join-Path $root 'bin\libunwind.dll') -Algorithm SHA256).Hash.ToLowerInvariant() -cne
        [string]$runtimeRecords[0].sha256) {
    throw 'Windows runtime dependency binding is invalid'
}
$sbom = Get-Content -LiteralPath (Join-Path $root 'sbom.cdx.json') -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 100
if ($sbom.bomFormat -ne 'CycloneDX' -or $sbom.specVersion -ne '1.6' -or
    @($sbom.components).Count -le 0 -or @($sbom.dependencies).Count -le 0) {
    throw 'CycloneDX SBOM is incomplete'
}
$sourceProperty = $sbom.metadata.properties | Where-Object name -eq 'tastegeo:source-commit'
if (@($sourceProperty).Count -ne 1 -or $sourceProperty.value -ne $manifest.source_commit) {
    throw 'SBOM source binding is invalid'
}
$inventory = Get-Content -LiteralPath (Join-Path $root 'dependency-inventory.json') -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 50
if ($inventory.schema_version -ne 1 -or $inventory.source_commit -ne $manifest.source_commit -or
    $inventory.rust_target -ne $manifest.rust_target -or $inventory.package_count -ne
        @($inventory.packages).Count -or $inventory.package_count -le 0) {
    throw 'dependency inventory binding is invalid'
}
Write-Output 'WINDOWS_NATIVE_PACKAGE_VERIFICATION=PASS'
Write-Output "WINDOWS_NATIVE_PACKAGE_FILE_COUNT=$($records.Count)"
Write-Output "WINDOWS_NATIVE_PACKAGE_DEPENDENCY_COUNT=$($inventory.package_count)"
Write-Output 'WINDOWS_NATIVE_PACKAGE_RELEASE_ELIGIBLE=false'
