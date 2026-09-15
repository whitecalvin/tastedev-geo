param(
    [Parameter(Mandatory)] [string]$OutputDirectory,
    [Parameter(Mandatory)] [string]$BinaryPath,
    [Parameter(Mandatory)] [string]$BinaryProvenancePath,
    [string]$SourceRevision = 'HEAD'
)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$maximumMetadataBytes = 64MB

function Invoke-GitText([string[]]$Arguments) {
    $text = (& git -C $root @Arguments 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($text)) {
        throw 'git source resolution failed'
    }
    $text
}

function Write-NewJson([string]$Path, [object]$Value, [int]$Depth = 30) {
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes((($Value | ConvertTo-Json -Depth $Depth) + "`n"))
    if ($bytes.Length -le 0 -or $bytes.Length -gt $maximumMetadataBytes) {
        throw 'generated metadata is outside the bounded size policy'
    }
    $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
    try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) } finally { $stream.Dispose() }
}

function Get-Record([string]$PackageRoot, [string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.LinkType -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0) { throw 'package input is not a non-empty regular file' }
    [ordered]@{
        path = [IO.Path]::GetRelativePath($PackageRoot, $item.FullName).Replace('\', '/')
        size_bytes = [int64]$item.Length
        sha256 = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $output) { throw 'output directory already exists' }
$parent = Split-Path -Parent $output
if (-not (Test-Path -LiteralPath $parent -PathType Container)) { throw 'output parent is unavailable' }

$revision = Invoke-GitText @('rev-parse', '--verify', "$SourceRevision`^{commit}")
$head = Invoke-GitText @('rev-parse', '--verify', 'HEAD^{commit}')
if ($revision -cne $head) { throw 'source revision must resolve to current HEAD' }
if (-not [string]::IsNullOrWhiteSpace((& git -C $root status --porcelain --untracked-files=no | Out-String).Trim())) {
    throw 'tracked source must be clean'
}

$binary = Get-Item -LiteralPath ([IO.Path]::GetFullPath($BinaryPath)) -Force
$provenanceItem = Get-Item -LiteralPath ([IO.Path]::GetFullPath($BinaryProvenancePath)) -Force
foreach ($item in @($binary, $provenanceItem)) {
    if ($item.LinkType -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        -not $item.Exists -or $item.Length -le 0) { throw 'Linux binary input is invalid' }
}
$magic = Get-Content -LiteralPath $binary.FullName -AsByteStream -TotalCount 4
if ($magic.Count -ne 4 -or $magic[0] -ne 0x7f -or $magic[1] -ne 0x45 -or
    $magic[2] -ne 0x4c -or $magic[3] -ne 0x46) { throw 'Linux binary is not ELF' }
$binaryDigest = (Get-FileHash -LiteralPath $binary.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
$provenance = Get-Content -LiteralPath $provenanceItem.FullName -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 30
if ([string]$provenance.source_commit -notmatch '^[0-9a-f]{40}$' -or
    [string]$provenance.candidate_sha256 -cne $binaryDigest) {
    throw 'Linux binary provenance binding is invalid'
}
$binarySourceRevision = [string]$provenance.source_commit
& git -C $root cat-file -e "$binarySourceRevision`^{commit}"
if ($LASTEXITCODE -ne 0) { throw 'Linux binary source revision is unavailable' }
$applicationPaths = @('Cargo.toml','Cargo.lock','crates','assets','packaging')
$applicationChanges = @(& git -C $root diff --name-only $binarySourceRevision $revision -- @applicationPaths)
if ($applicationChanges.Count -ne 0) {
    throw 'application build inputs changed after the Linux binary source revision'
}

$temporary = Join-Path ([IO.Path]::GetTempPath()) ("tastegeo-linux-package-$PID-$([guid]::NewGuid().ToString('N'))")
$staging = Join-Path $parent (".tastegeo-linux-package-$PID-$([guid]::NewGuid().ToString('N'))")
try {
    $source = Join-Path $temporary 'source'
    $archive = Join-Path $temporary 'source.tar'
    [IO.Directory]::CreateDirectory($source) | Out-Null
    [IO.Directory]::CreateDirectory($staging) | Out-Null
    & git -C $root archive --format=tar --output=$archive $revision
    if ($LASTEXITCODE -ne 0) { throw 'source archive creation failed' }
    & tar -xf $archive -C $source
    if ($LASTEXITCODE -ne 0) { throw 'source archive extraction failed' }

    $metadataText = (& cargo metadata --manifest-path (Join-Path $source 'Cargo.toml') --locked --offline `
        --filter-platform x86_64-unknown-linux-gnu --format-version 1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or $metadataText.Length -gt $maximumMetadataBytes) {
        throw 'bounded Cargo metadata generation failed'
    }
    $metadata = $metadataText | ConvertFrom-Json -Depth 100
    $serverPackage = $metadata.packages | Where-Object name -eq 'tastegeo-server' | Select-Object -First 1
    if ($null -eq $serverPackage) { throw 'tastegeo-server package is absent from Cargo metadata' }
    $components = @($metadata.packages | Sort-Object name, version | ForEach-Object {
        [ordered]@{ type='library'; 'bom-ref'=[string]$_.id; name=[string]$_.name; version=[string]$_.version;
            purl="pkg:cargo/$([uri]::EscapeDataString([string]$_.name))@$([uri]::EscapeDataString([string]$_.version))" }
    })
    $dependencies = @($metadata.resolve.nodes | Sort-Object id | ForEach-Object {
        [ordered]@{ ref=[string]$_.id; dependsOn=@($_.dependencies | ForEach-Object {[string]$_} | Sort-Object) }
    })
    $sbom = [ordered]@{
        bomFormat='CycloneDX'; specVersion='1.6'; version=1
        metadata=[ordered]@{
            component=[ordered]@{type='application';'bom-ref'="tastegeo:$revision";name='TasteGeo';version=[string]$serverPackage.version}
            properties=@(
                [ordered]@{name='tastegeo:source-commit';value=$revision},
                [ordered]@{name='tastegeo:binary-source-commit';value=$binarySourceRevision},
                [ordered]@{name='tastegeo:rust-target';value='x86_64-unknown-linux-gnu'}
            )
        }
        components=$components; dependencies=$dependencies
    }
    $inventory = [ordered]@{
        schema_version=1; source_commit=$revision; binary_source_commit=$binarySourceRevision
        rust_target='x86_64-unknown-linux-gnu'; package_count=$metadata.packages.Count
        packages=@($metadata.packages | Sort-Object name,version | ForEach-Object {
            [ordered]@{name=[string]$_.name;version=[string]$_.version;source=$(if($null -eq $_.source){'workspace'}else{[string]$_.source})}
        })
    }

    foreach ($directory in @('bin','config','docs','packaging','provenance','tools')) {
        [IO.Directory]::CreateDirectory((Join-Path $staging $directory)) | Out-Null
    }
    Copy-Item -LiteralPath $binary.FullName -Destination (Join-Path $staging 'bin\tastegeo-server')
    Copy-Item -LiteralPath (Join-Path $source 'Cargo.lock') -Destination $staging
    Copy-Item -LiteralPath (Join-Path $source 'LICENSE.md') -Destination $staging
    Copy-Item -LiteralPath (Join-Path $source 'THIRD_PARTY_NOTICES.md') -Destination $staging
    Copy-Item -LiteralPath (Join-Path $source 'docs\native-config.example.json') -Destination (Join-Path $staging 'config')
    Copy-Item -LiteralPath (Join-Path $source 'docs\operations\native-deployment.md') -Destination (Join-Path $staging 'docs')
    Copy-Item -LiteralPath (Join-Path $source 'packaging\linux\tastegeo.service') -Destination (Join-Path $staging 'packaging')
    Copy-Item -LiteralPath (Join-Path $source 'packaging\linux\install-daemon.sh') -Destination (Join-Path $staging 'packaging')
    Copy-Item -LiteralPath (Join-Path $source 'packaging\linux\remove-daemon.sh') -Destination (Join-Path $staging 'packaging')
    Copy-Item -LiteralPath $provenanceItem.FullName -Destination (Join-Path $staging 'provenance\binary-provenance.json')
    Copy-Item -LiteralPath (Join-Path $source 'tools\verify-linux-native-package.ps1') -Destination (Join-Path $staging 'tools')
    Write-NewJson (Join-Path $staging 'dependency-inventory.json') $inventory 100
    Write-NewJson (Join-Path $staging 'sbom.cdx.json') $sbom 100

    $payload = @(Get-ChildItem -LiteralPath $staging -Recurse -File | ForEach-Object {
        Get-Record $staging $_.FullName
    } | Sort-Object path)
    $manifest = [ordered]@{
        schema_version=1; product='TasteGeo'; profile='native-linux-x86_64-preview-v1'; decision='pass'
        release_eligible=$false
        release_ineligible_reason='independent signature and actual Linux runtime qualification are pending'
        source_commit=$revision; binary_source_commit=$binarySourceRevision
        application_input_equivalence=$true
        source_archive_sha256=(Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
        binary_provenance_sha256=(Get-FileHash -LiteralPath $provenanceItem.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        cargo_locked=$true; all_features=$true; rust_target='x86_64-unknown-linux-gnu'; files=$payload
    }
    Write-NewJson (Join-Path $staging 'native-package-manifest.json') $manifest 100
    Move-Item -LiteralPath $staging -Destination $output
    Write-Output 'LINUX_NATIVE_PACKAGE=PASS'
    Write-Output 'LINUX_NATIVE_PACKAGE_BUILD_REUSED=true'
    Write-Output 'LINUX_NATIVE_PACKAGE_RELEASE_ELIGIBLE=false'
} finally {
    if (Test-Path -LiteralPath $temporary) { Remove-Item -LiteralPath $temporary -Recurse -Force }
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
}
