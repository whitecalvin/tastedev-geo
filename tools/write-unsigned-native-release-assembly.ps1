param(
    [Parameter(Mandatory)] [string]$WindowsPackageDirectory,
    [Parameter(Mandatory)] [string]$LinuxPackageDirectory,
    [Parameter(Mandatory)] [string]$OutputDirectory,
    [string]$SourceRevision = 'HEAD'
)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $output) { throw 'assembly output already exists' }
$parent = Split-Path -Parent $output
if (-not (Test-Path -LiteralPath $parent -PathType Container)) { throw 'assembly parent is unavailable' }
$revision = (& git -C $root rev-parse --verify "$SourceRevision`^{commit}" 2>$null | Out-String).Trim()
$head = (& git -C $root rev-parse --verify 'HEAD^{commit}' 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $revision -cne $head -or $revision -notmatch '^[0-9a-f]{40}$') {
    throw 'assembly source must be current HEAD'
}
if (-not [string]::IsNullOrWhiteSpace((& git -C $root status --porcelain --untracked-files=no | Out-String).Trim())) {
    throw 'tracked source must be clean before assembly'
}

$windows = [IO.Path]::GetFullPath($WindowsPackageDirectory)
$linux = [IO.Path]::GetFullPath($LinuxPackageDirectory)
$windowsManifest = Get-Content -LiteralPath (Join-Path $windows 'native-package-manifest.json') -Raw |
    ConvertFrom-Json -Depth 100
$linuxManifest = Get-Content -LiteralPath (Join-Path $linux 'native-package-manifest.json') -Raw |
    ConvertFrom-Json -Depth 100
$applicationPaths = @('Cargo.toml','Cargo.lock','crates','assets','packaging')
foreach ($packageRevision in @([string]$windowsManifest.source_commit,[string]$linuxManifest.source_commit)) {
    if ($packageRevision -notmatch '^[0-9a-f]{40}$') { throw 'platform package source revision is invalid' }
    & git -C $root cat-file -e "$packageRevision`^{commit}"
    if ($LASTEXITCODE -ne 0) { throw 'platform package source revision is unavailable' }
    if (@(& git -C $root diff --name-only $packageRevision $revision -- @applicationPaths).Count -ne 0) {
        throw 'application build inputs differ between a platform package and assembly source'
    }
}
$windowsVerification = @(& (Join-Path $PSScriptRoot 'verify-windows-native-package.ps1') `
    -PackageDirectory $windows -ExpectedSourceRevision $windowsManifest.source_commit)
if ('WINDOWS_NATIVE_PACKAGE_VERIFICATION=PASS' -notin $windowsVerification) {
    throw 'Windows native package verification failed'
}
$linuxVerification = @(& (Join-Path $PSScriptRoot 'verify-linux-native-package.ps1') `
    -PackageDirectory $linux -ExpectedSourceRevision $linuxManifest.source_commit)
if ('LINUX_NATIVE_PACKAGE_VERIFICATION=PASS' -notin $linuxVerification) {
    throw 'Linux native package verification failed'
}

$staging = Join-Path $parent (".tastegeo-unsigned-assembly-$PID-$([guid]::NewGuid().ToString('N'))")
try {
    foreach ($directory in @('artifacts','metadata','tools')) {
        [IO.Directory]::CreateDirectory((Join-Path $staging $directory)) | Out-Null
    }
    $windowsArchive = Join-Path $staging 'artifacts\tastegeo-windows-x86_64.zip'
    $linuxArchive = Join-Path $staging 'artifacts\tastegeo-linux-x86_64.tar'
    Compress-Archive -Path (Join-Path $windows '*') -DestinationPath $windowsArchive `
        -CompressionLevel Optimal
    & tar -cf $linuxArchive -C $linux .
    if ($LASTEXITCODE -ne 0) { throw 'Linux package archive creation failed' }
    $sourceArchive = Join-Path $staging 'artifacts\tastegeo-source.tar'
    & git -C $root archive --format=tar --output=$sourceArchive $revision
    if ($LASTEXITCODE -ne 0) { throw 'source archive creation failed' }

    Copy-Item -LiteralPath (Join-Path $windows 'native-package-manifest.json') `
        -Destination (Join-Path $staging 'metadata\windows-native-package-manifest.json')
    Copy-Item -LiteralPath (Join-Path $linux 'native-package-manifest.json') `
        -Destination (Join-Path $staging 'metadata\linux-native-package-manifest.json')
    Copy-Item -LiteralPath (Join-Path $windows 'sbom.cdx.json') `
        -Destination (Join-Path $staging 'metadata\windows-sbom.cdx.json')
    Copy-Item -LiteralPath (Join-Path $linux 'sbom.cdx.json') `
        -Destination (Join-Path $staging 'metadata\linux-sbom.cdx.json')
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE.md') -Destination $staging
    Copy-Item -LiteralPath (Join-Path $root 'THIRD_PARTY_NOTICES.md') -Destination $staging
    foreach ($tool in @('verify-unsigned-native-release-assembly.ps1',
            'verify-windows-native-package.ps1','verify-linux-native-package.ps1')) {
        Copy-Item -LiteralPath (Join-Path $root "tools\$tool") -Destination (Join-Path $staging 'tools')
    }

    $provenance = [ordered]@{
        schema_version=1; product='TasteGeo'; source_commit=$revision; signed=$false
        release_eligible=$false
        release_ineligible_reason='independent signatures and production qualifications are pending'
        packages=@(
            [ordered]@{profile=$windowsManifest.profile;source_commit=$windowsManifest.source_commit;
                application_input_equivalence=$true;
                binary_sha256=(@($windowsManifest.files | Where-Object path -eq 'bin/tastegeo-server.exe')[0].sha256)},
            [ordered]@{profile=$linuxManifest.profile;source_commit=$linuxManifest.source_commit;
                application_input_equivalence=$true;
                binary_source_commit=$linuxManifest.binary_source_commit;
                binary_sha256=(@($linuxManifest.files | Where-Object path -eq 'bin/tastegeo-server')[0].sha256)}
        )
    }
    $utf8 = [Text.UTF8Encoding]::new($false)
    [IO.File]::WriteAllText((Join-Path $staging 'metadata\unsigned-release-provenance.json'),
        (($provenance | ConvertTo-Json -Depth 30) + "`n"), $utf8)

    $payload = @(Get-ChildItem -LiteralPath $staging -Recurse -File | Sort-Object FullName | ForEach-Object {
        [ordered]@{
            path=[IO.Path]::GetRelativePath($staging,$_.FullName).Replace('\','/')
            size_bytes=[int64]$_.Length
            sha256=(Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    })
    $manifest = [ordered]@{
        schema_version=1; product='TasteGeo'; assembly='unsigned-native-windows-linux-v1'
        decision='pass'; signed=$false; release_eligible=$false; source_commit=$revision
        files=$payload
    }
    [IO.File]::WriteAllText((Join-Path $staging 'assembly-manifest.json'),
        (($manifest | ConvertTo-Json -Depth 50) + "`n"), $utf8)
    $checksumRecords = @(Get-ChildItem -LiteralPath $staging -Recurse -File |
        Where-Object Name -ne 'SHA256SUMS.txt' | Sort-Object FullName | ForEach-Object {
            $relative=[IO.Path]::GetRelativePath($staging,$_.FullName).Replace('\','/')
            "{0}  {1}" -f (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant(),$relative
        })
    [IO.File]::WriteAllLines((Join-Path $staging 'SHA256SUMS.txt'),$checksumRecords,$utf8)
    Move-Item -LiteralPath $staging -Destination $output
    Write-Output 'UNSIGNED_NATIVE_RELEASE_ASSEMBLY=PASS'
    Write-Output 'UNSIGNED_NATIVE_RELEASE_ASSEMBLY_RELEASE_ELIGIBLE=false'
} finally {
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
}
