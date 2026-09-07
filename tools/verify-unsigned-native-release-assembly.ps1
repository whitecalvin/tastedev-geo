param(
    [Parameter(Mandatory)] [string]$AssemblyDirectory,
    [Parameter(Mandatory)] [string]$ExtractionDirectory,
    [string]$ExpectedSourceRevision
)

$ErrorActionPreference = 'Stop'
$assembly = [IO.Path]::GetFullPath($AssemblyDirectory)
$extract = [IO.Path]::GetFullPath($ExtractionDirectory)
if (-not (Test-Path -LiteralPath $assembly -PathType Container)) { throw 'assembly is unavailable' }
if (Test-Path -LiteralPath $extract) { throw 'extraction directory must not exist' }
$extractParent = Split-Path -Parent $extract
if (-not (Test-Path -LiteralPath $extractParent -PathType Container)) { throw 'extraction parent is unavailable' }

$manifest = Get-Content -LiteralPath (Join-Path $assembly 'assembly-manifest.json') -Raw |
    ConvertFrom-Json -Depth 100
if ($manifest.schema_version -ne 1 -or $manifest.product -cne 'TasteGeo' -or
    $manifest.assembly -cne 'unsigned-native-windows-linux-v1' -or
    $manifest.decision -cne 'pass' -or $manifest.signed -ne $false -or
    $manifest.release_eligible -ne $false -or [string]$manifest.source_commit -notmatch '^[0-9a-f]{40}$') {
    throw 'assembly manifest contract is invalid'
}
if ($ExpectedSourceRevision -and -not ([string]$manifest.source_commit).StartsWith(
        $ExpectedSourceRevision,[StringComparison]::OrdinalIgnoreCase)) {
    throw 'assembly source revision does not match'
}
$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$prefix = $assembly.TrimEnd('\','/') + [IO.Path]::DirectorySeparatorChar
foreach ($record in @($manifest.files)) {
    $relative=[string]$record.path
    if (-not $seen.Add($relative) -or [string]$record.sha256 -notmatch '^[0-9a-f]{64}$' -or
        [int64]$record.size_bytes -le 0) { throw 'assembly record is invalid' }
    $path=[IO.Path]::GetFullPath((Join-Path $assembly $relative))
    if (-not $path.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)) {
        throw 'assembly path escapes its root'
    }
    $item=Get-Item -LiteralPath $path -Force
    if ($item.LinkType -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -ne [int64]$record.size_bytes -or
        (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -cne [string]$record.sha256) {
        throw 'assembly payload digest mismatch'
    }
}
foreach ($required in @('artifacts/tastegeo-windows-x86_64.zip','artifacts/tastegeo-linux-x86_64.tar',
        'artifacts/tastegeo-source.tar','metadata/windows-sbom.cdx.json','metadata/linux-sbom.cdx.json',
        'metadata/unsigned-release-provenance.json','LICENSE.md','THIRD_PARTY_NOTICES.md',
        'tools/verify-windows-native-package.ps1','tools/verify-linux-native-package.ps1')) {
    if (-not $seen.Contains($required)) { throw "assembly payload is incomplete: $required" }
}

$checksums = Get-Content -LiteralPath (Join-Path $assembly 'SHA256SUMS.txt') -Encoding UTF8
if ($checksums.Count -ne @($manifest.files).Count + 1) {
    throw 'SHA256SUMS cardinality is invalid'
}
foreach ($line in $checksums) {
    if ($line -notmatch '^([0-9a-f]{64})  (.+)$') { throw 'SHA256SUMS record is invalid' }
    $path=[IO.Path]::GetFullPath((Join-Path $assembly $Matches[2]))
    if (-not $path.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase) -or
        (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -cne $Matches[1]) {
        throw 'SHA256SUMS verification failed'
    }
}

[IO.Directory]::CreateDirectory($extract) | Out-Null
$windowsExtract = Join-Path $extract 'windows'
$linuxExtract = Join-Path $extract 'linux'
[IO.Directory]::CreateDirectory($windowsExtract) | Out-Null
[IO.Directory]::CreateDirectory($linuxExtract) | Out-Null
Expand-Archive -LiteralPath (Join-Path $assembly 'artifacts\tastegeo-windows-x86_64.zip') `
    -DestinationPath $windowsExtract
& tar -xf (Join-Path $assembly 'artifacts\tastegeo-linux-x86_64.tar') -C $linuxExtract
if ($LASTEXITCODE -ne 0) { throw 'Linux package extraction failed' }
$windowsVerification = @(& (Join-Path $assembly 'tools\verify-windows-native-package.ps1') `
    -PackageDirectory $windowsExtract -ExpectedSourceRevision $manifest.source_commit)
if ('WINDOWS_NATIVE_PACKAGE_VERIFICATION=PASS' -notin $windowsVerification) {
    throw 'extracted Windows package verification failed'
}
$linuxVerification = @(& (Join-Path $assembly 'tools\verify-linux-native-package.ps1') `
    -PackageDirectory $linuxExtract -ExpectedSourceRevision $manifest.source_commit)
if ('LINUX_NATIVE_PACKAGE_VERIFICATION=PASS' -notin $linuxVerification) {
    throw 'extracted Linux package verification failed'
}

Write-Output 'UNSIGNED_NATIVE_RELEASE_ASSEMBLY_VERIFICATION=PASS'
Write-Output 'UNSIGNED_NATIVE_RELEASE_ASSEMBLY_SIGNATURE_PRESENT=false'
Write-Output 'UNSIGNED_NATIVE_RELEASE_ASSEMBLY_RELEASE_ELIGIBLE=false'
