param(
    [Parameter(Mandatory)]
    [string]$OutputDirectory,
    [string]$SourceRevision = 'HEAD'
)

$ErrorActionPreference = 'Stop'
$rust = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$maximumMetadataBytes = 64MB

function Invoke-GitText([string[]]$Arguments) {
    $text = (& git -C $rust @Arguments 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($text)) {
        throw 'git source resolution failed'
    }
    return $text
}

function Write-CreateNewUtf8Json([string]$Path, [object]$Value, [int]$Depth = 20) {
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes(
        (($Value | ConvertTo-Json -Depth $Depth) + "`n"))
    if ($bytes.Length -le 0 -or $bytes.Length -gt $maximumMetadataBytes) {
        throw 'generated metadata is outside the bounded size policy'
    }
    $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew,
        [IO.FileAccess]::Write, [IO.FileShare]::None)
    try {
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    } finally { $stream.Dispose() }
}

function Get-RelativeSha256([string]$Root, [string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0) {
        throw 'package input is not a non-empty regular file'
    }
    return [ordered]@{
        path = [IO.Path]::GetRelativePath($Root, $item.FullName).Replace('\', '/')
        size_bytes = [int64]$item.Length
        sha256 = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

if (-not $IsWindows) { throw 'Windows native package creation requires Windows' }
$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $output) { throw 'output directory already exists' }
$outputParent = Split-Path -Parent $output
if (-not (Test-Path -LiteralPath $outputParent -PathType Container)) {
    throw 'output parent is unavailable'
}

$head = Invoke-GitText @('rev-parse', '--verify', 'HEAD^{commit}')
$revision = Invoke-GitText @('rev-parse', '--verify', "$SourceRevision^{commit}")
if ($revision -ne $head) { throw 'source revision must resolve to current HEAD' }
if (-not [string]::IsNullOrWhiteSpace((& git -C $rust diff --name-only HEAD -- | Out-String).Trim())) {
    throw 'tracked source differs from the selected commit'
}

$temporary = Join-Path ([IO.Path]::GetTempPath()) `
    ("tastegeo-native-package-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
$staging = Join-Path $outputParent `
    (".tastegeo-native-package-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
try {
    $source = Join-Path $temporary 'source'
    $build = Join-Path $temporary 'target'
    $archive = Join-Path $temporary 'source.tar'
    [IO.Directory]::CreateDirectory($source) | Out-Null
    [IO.Directory]::CreateDirectory($staging) | Out-Null

    & git -C $rust archive --format=tar --output=$archive $revision
    if ($LASTEXITCODE -ne 0) { throw 'source archive creation failed' }
    & tar -xf $archive -C $source
    if ($LASTEXITCODE -ne 0) { throw 'source archive extraction failed' }

    $previousTarget = [Environment]::GetEnvironmentVariable('CARGO_TARGET_DIR', 'Process')
    try {
        [Environment]::SetEnvironmentVariable('CARGO_TARGET_DIR', $build, 'Process')
        & cargo build --manifest-path (Join-Path $source 'Cargo.toml') `
            --locked --release --all-features -p tastegeo-server --bin tastegeo-server
        if ($LASTEXITCODE -ne 0) { throw 'native release build failed' }
        $metadataText = (& cargo metadata --manifest-path (Join-Path $source 'Cargo.toml') `
                --locked --offline --format-version 1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or $metadataText.Length -gt $maximumMetadataBytes) {
            throw 'bounded Cargo metadata generation failed'
        }
    } finally {
        [Environment]::SetEnvironmentVariable('CARGO_TARGET_DIR', $previousTarget, 'Process')
    }

    $metadata = $metadataText | ConvertFrom-Json -Depth 100
    $components = @($metadata.packages | Sort-Object name, version | ForEach-Object {
        [ordered]@{
            type = 'library'
            'bom-ref' = [string]$_.id
            name = [string]$_.name
            version = [string]$_.version
            purl = "pkg:cargo/$([uri]::EscapeDataString([string]$_.name))@$([uri]::EscapeDataString([string]$_.version))"
        }
    })
    $dependencies = @($metadata.resolve.nodes | Sort-Object id | ForEach-Object {
        [ordered]@{
            ref = [string]$_.id
            dependsOn = @($_.dependencies | ForEach-Object { [string]$_ } | Sort-Object)
        }
    })
    $serverPackage = $metadata.packages | Where-Object name -eq 'tastegeo-server' | Select-Object -First 1
    if ($null -eq $serverPackage) { throw 'tastegeo-server package is absent from Cargo metadata' }
    $sbom = [ordered]@{
        bomFormat = 'CycloneDX'
        specVersion = '1.6'
        version = 1
        metadata = [ordered]@{
            component = [ordered]@{
                type = 'application'
                'bom-ref' = "tastegeo:$revision"
                name = 'TasteGeo'
                version = [string]$serverPackage.version
            }
            properties = @(
                [ordered]@{ name = 'tastegeo:source-commit'; value = $revision },
                [ordered]@{ name = 'tastegeo:rust-target'; value = 'x86_64-pc-windows-msvc' }
            )
        }
        components = $components
        dependencies = $dependencies
    }
    $inventory = [ordered]@{
        schema_version = 1
        source_commit = $revision
        rust_target = 'x86_64-pc-windows-msvc'
        package_count = $metadata.packages.Count
        packages = @($metadata.packages | Sort-Object name, version | ForEach-Object {
            [ordered]@{
                name = [string]$_.name
                version = [string]$_.version
                source = if ($null -eq $_.source) { 'workspace' } else { [string]$_.source }
            }
        })
    }

    $binDirectory = Join-Path $staging 'bin'
    $configDirectory = Join-Path $staging 'config'
    $toolsDirectory = Join-Path $staging 'tools'
    $docsDirectory = Join-Path $staging 'docs'
    foreach ($directory in @($binDirectory, $configDirectory, $toolsDirectory, $docsDirectory)) {
        [IO.Directory]::CreateDirectory($directory) | Out-Null
    }
    Copy-Item -LiteralPath (Join-Path $build 'release\server.exe') `
        -Destination (Join-Path $binDirectory 'tastegeo-server.exe')
    $clang = Get-Command clang.exe -ErrorAction Stop
    $llvmDirectory = Split-Path -Parent $clang.Source
    $importReader = Join-Path $llvmDirectory 'llvm-readobj.exe'
    $libunwind = Join-Path $llvmDirectory 'libunwind.dll'
    if (-not (Test-Path -LiteralPath $importReader -PathType Leaf)) {
        throw 'the LLVM import reader used by the Windows build is unavailable'
    }
    $imports = (& $importReader --coff-imports (Join-Path $binDirectory 'tastegeo-server.exe') |
        Out-String)
    if ($LASTEXITCODE -ne 0) {
        throw 'the Windows binary import table is unreadable'
    }
    $requiresLibunwind = $imports -match '(?im)^\s*Name:\s*libunwind\.dll\s*$'
    $runtimeDependencyRecords = @()
    if ($requiresLibunwind) {
        if (-not (Test-Path -LiteralPath $libunwind -PathType Leaf)) {
            throw 'the imported LLVM runtime is unavailable'
        }
        Copy-Item -LiteralPath $libunwind -Destination (Join-Path $binDirectory 'libunwind.dll')
        $runtimeDependencyRecords = @([ordered]@{
            name = 'libunwind.dll'
            provider = 'LLVM toolchain adjacent to clang.exe used for the build'
            sha256 = (Get-FileHash -LiteralPath $libunwind -Algorithm SHA256).Hash.ToLowerInvariant()
        })
    }
    $runtimeDependencies = [ordered]@{
        schema_version = 1
        rust_target = 'x86_64-pc-windows-msvc'
        dependencies = $runtimeDependencyRecords
    }
    Copy-Item -LiteralPath (Join-Path $source 'Cargo.lock') -Destination (Join-Path $staging 'Cargo.lock')
    Copy-Item -LiteralPath (Join-Path $source 'LICENSE.md') -Destination $staging
    Copy-Item -LiteralPath (Join-Path $source 'THIRD_PARTY_NOTICES.md') -Destination $staging
    Copy-Item -LiteralPath (Join-Path $source 'docs\native-config.example.json') `
        -Destination (Join-Path $configDirectory 'native-config.example.json')
    Copy-Item -LiteralPath (Join-Path $source 'docs\operations\native-deployment.md') `
        -Destination (Join-Path $docsDirectory 'native-deployment.md')
    foreach ($tool in @('install-windows-native-service.ps1', 'remove-windows-native-service.ps1',
            'verify-windows-native-package.ps1')) {
        Copy-Item -LiteralPath (Join-Path $source "tools\$tool") -Destination (Join-Path $toolsDirectory $tool)
    }
    Write-CreateNewUtf8Json (Join-Path $staging 'dependency-inventory.json') $inventory
    Write-CreateNewUtf8Json (Join-Path $staging 'runtime-dependencies.json') $runtimeDependencies
    Write-CreateNewUtf8Json (Join-Path $staging 'sbom.cdx.json') $sbom 100

    $payload = @(
        Get-RelativeSha256 $staging (Join-Path $binDirectory 'tastegeo-server.exe')
        Get-RelativeSha256 $staging (Join-Path $staging 'Cargo.lock')
        Get-RelativeSha256 $staging (Join-Path $staging 'LICENSE.md')
        Get-RelativeSha256 $staging (Join-Path $staging 'THIRD_PARTY_NOTICES.md')
        Get-RelativeSha256 $staging (Join-Path $configDirectory 'native-config.example.json')
        Get-RelativeSha256 $staging (Join-Path $docsDirectory 'native-deployment.md')
        Get-RelativeSha256 $staging (Join-Path $toolsDirectory 'install-windows-native-service.ps1')
        Get-RelativeSha256 $staging (Join-Path $toolsDirectory 'remove-windows-native-service.ps1')
        Get-RelativeSha256 $staging (Join-Path $toolsDirectory 'verify-windows-native-package.ps1')
        Get-RelativeSha256 $staging (Join-Path $staging 'dependency-inventory.json')
        Get-RelativeSha256 $staging (Join-Path $staging 'runtime-dependencies.json')
        Get-RelativeSha256 $staging (Join-Path $staging 'sbom.cdx.json')
    )
    if ($requiresLibunwind) {
        $payload += Get-RelativeSha256 $staging (Join-Path $binDirectory 'libunwind.dll')
    }
    $payload = @($payload | Sort-Object path)
    $manifest = [ordered]@{
        schema_version = 1
        product = 'TasteGeo'
        profile = 'native-windows-v1'
        decision = 'pass'
        release_eligible = $false
        release_ineligible_reason = 'independent signature and actual Windows service qualification are pending'
        source_commit = $revision
        source_archive_sha256 = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
        cargo_locked = $true
        all_features = $true
        rust_target = 'x86_64-pc-windows-msvc'
        files = $payload
    }
    Write-CreateNewUtf8Json (Join-Path $staging 'native-package-manifest.json') $manifest
    Move-Item -LiteralPath $staging -Destination $output
    Write-Output 'WINDOWS_NATIVE_PACKAGE=PASS'
    Write-Output 'WINDOWS_NATIVE_PACKAGE_RELEASE_ELIGIBLE=false'
} finally {
    if (Test-Path -LiteralPath $temporary) { Remove-Item -LiteralPath $temporary -Recurse -Force }
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
}
