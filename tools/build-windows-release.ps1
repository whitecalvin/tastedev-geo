[CmdletBinding()]
param(
    [switch]$SkipQuality,
    [switch]$PrepareExecutableOnly,
    [switch]$UsePreparedExecutable,
    [ValidateSet('all', 'wix', 'nsis')][string]$InstallerFormat = 'all',
    [switch]$Plan
)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$manifestPath = Join-Path $root 'crates\tastegeo-server\Cargo.toml'
$versionMatch = [regex]::Match(
    (Get-Content -LiteralPath $manifestPath -Raw),
    '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"'
)
if (-not $versionMatch.Success) { throw 'TasteGeo server version is unavailable.' }
$version = $versionMatch.Groups[1].Value
$output = Join-Path $root 'artifacts\release\windows-x86_64'
$executable = Join-Path $output 'tastegeo-server.exe'
$packageName = "tastegeo_${version}_windows_x64.zip"
$packagePath = Join-Path $output $packageName
$msiPath = Join-Path $output "tastegeo_${version}_windows_x64.msi"
$nsisPath = Join-Path $output "tastegeo_${version}_windows_x64-setup.exe"

if ($PrepareExecutableOnly -and $UsePreparedExecutable) {
    throw 'PrepareExecutableOnly and UsePreparedExecutable cannot be combined.'
}
Write-Output "TasteGeo Windows x64 release $version"
Write-Output 'Authenticode: local Azure Artifact Signing'
Write-Output "Package: $packageName"
Write-Output "MSI: $([IO.Path]::GetFileName($msiPath))"
Write-Output "NSIS: $([IO.Path]::GetFileName($nsisPath))"
if ($Plan) {
    Write-Output 'Plan only: no Rust gate, build, signing, or package output was changed.'
    exit 0
}
if (-not $IsWindows -or -not [Environment]::Is64BitOperatingSystem) {
    throw 'TasteGeo Windows release requires a 64-bit Windows host.'
}
$nssmCommand = Get-Command nssm.exe -CommandType Application -ErrorAction SilentlyContinue
if ($null -eq $nssmCommand) { throw 'NSSM is required as a bundled Windows service manager.' }
$nssmPath = $nssmCommand.Source

[IO.Directory]::CreateDirectory($output) | Out-Null
if (-not $UsePreparedExecutable) {
    . (Join-Path $PSScriptRoot 'initialize-rust-toolchain.ps1')
    if (-not $SkipQuality) {
        & $env:CARGO fmt --all -- --check
        if ($LASTEXITCODE -ne 0) { throw 'Rust format gate failed.' }
        & $env:CARGO clippy --workspace --all-targets --all-features --locked -- -D warnings
        if ($LASTEXITCODE -ne 0) { throw 'Rust Clippy gate failed.' }
        & $env:CARGO test --workspace --all-features --locked
        if ($LASTEXITCODE -ne 0) { throw 'Rust Debug test gate failed.' }
        & $env:CARGO test --workspace --all-features --locked --release
        if ($LASTEXITCODE -ne 0) { throw 'Rust Release test gate failed.' }
    }
    & $env:CARGO build --locked --release --all-features -p tastegeo-server --bin tastegeo-server
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Windows release build failed.' }
    $built = Join-Path $root 'target\release\tastegeo-server.exe'
    if (-not (Test-Path -LiteralPath $built -PathType Leaf)) {
        throw "Built TasteGeo executable is missing: $built"
    }
    Copy-Item -LiteralPath $built -Destination $executable -Force
}
elseif (-not (Test-Path -LiteralPath $executable -PathType Leaf)) {
    throw 'Prepared TasteGeo Windows executable is missing.'
}

$magic = Get-Content -LiteralPath $executable -AsByteStream -TotalCount 2
if ($magic.Count -ne 2 -or $magic[0] -ne 0x4d -or $magic[1] -ne 0x5a) {
    throw 'TasteGeo Windows executable is not a PE file.'
}
if ($PrepareExecutableOnly) {
    Write-Output "TasteGeo executable prepared for signing: $executable"
    exit 0
}

$stageParent = Join-Path $root 'artifacts\staging'
[IO.Directory]::CreateDirectory($stageParent) | Out-Null
$stage = Join-Path $stageParent ("tastegeo-windows-$PID-" + [guid]::NewGuid().ToString('N'))
$packageRootName = "tastegeo_${version}_windows_x64"
$packageRoot = Join-Path $stage $packageRootName
try {
    [IO.Directory]::CreateDirectory($packageRoot) | Out-Null
    foreach ($mapping in @(
        @{ Source = $executable; Name = 'tastegeo-server.exe' },
        @{ Source = (Join-Path $root 'docs\native-config.example.json'); Name = 'native-config.example.json' },
        @{ Source = (Join-Path $root 'docs\operations\native-deployment.md'); Name = 'native-deployment.md' },
        @{ Source = (Join-Path $root 'tools\install-windows-native-service.ps1'); Name = 'install-windows-native-service.ps1' },
        @{ Source = (Join-Path $root 'tools\remove-windows-native-service.ps1'); Name = 'remove-windows-native-service.ps1' },
        @{ Source = (Join-Path $root 'packaging\windows\register-service.ps1'); Name = 'register-service.ps1' },
        @{ Source = (Join-Path $root 'packaging\windows\unregister-service.ps1'); Name = 'unregister-service.ps1' },
        @{ Source = $nssmPath; Name = 'nssm.exe' },
        @{ Source = (Join-Path $root 'LICENSE.md'); Name = 'LICENSE.md' },
        @{ Source = (Join-Path $root 'THIRD_PARTY_NOTICES.md'); Name = 'THIRD_PARTY_NOTICES.md' }
    )) {
        if (-not (Test-Path -LiteralPath $mapping.Source -PathType Leaf)) {
            throw "Windows release payload is missing: $($mapping.Source)"
        }
        Copy-Item -LiteralPath $mapping.Source -Destination (Join-Path $packageRoot $mapping.Name)
    }
    Set-Content -LiteralPath (Join-Path $packageRoot 'release-version.txt') -Value $version -Encoding ascii
    if (Test-Path -LiteralPath $packagePath) { Remove-Item -LiteralPath $packagePath -Force }
    Compress-Archive -LiteralPath $packageRoot -DestinationPath $packagePath -CompressionLevel Optimal

    $packager = Get-Command cargo-packager.exe -CommandType Application -ErrorAction SilentlyContinue
    if ($null -eq $packager) { throw 'cargo-packager 0.11.8 or newer is required for MSI and NSIS packaging.' }
    $installerOutput = Join-Path $stage 'installers'
    [IO.Directory]::CreateDirectory($installerOutput) | Out-Null
    $packagerConfigPath = Join-Path $stage 'packager.windows.json'
    [string[]]$packagerFormats = if ($InstallerFormat -eq 'all') {
        @('wix', 'nsis')
    } else {
        @($InstallerFormat)
    }
    $packagerConfig = [ordered]@{
        name='tastegeo'; productName='TasteGeo'; version=$version
        identifier='com.gxsoft.tastedev.geo'; publisher='GXSOFT'
        description='TasteGeo native geospatial server'
        authors=@('GXSOFT'); licenseFile=(Join-Path $root 'LICENSE.md')
        binaries=@([ordered]@{ path='tastegeo-server'; main=$true })
        binariesDir=$output
        outDir=$installerOutput
        formats=$packagerFormats
        resources=@(
            [ordered]@{src=(Join-Path $root 'docs\native-config.example.json');target='native-config.example.json'},
            [ordered]@{src=(Join-Path $root 'tools\install-windows-native-service.ps1');target='install-windows-native-service.ps1'},
            [ordered]@{src=(Join-Path $root 'tools\remove-windows-native-service.ps1');target='remove-windows-native-service.ps1'},
            [ordered]@{src=(Join-Path $root 'packaging\windows\register-service.ps1');target='register-service.ps1'},
            [ordered]@{src=(Join-Path $root 'packaging\windows\unregister-service.ps1');target='unregister-service.ps1'},
            [ordered]@{src=$nssmPath;target='nssm.exe'}
        )
        windows=[ordered]@{ allowDowngrades=$false }
        nsis=[ordered]@{ installMode='perMachine'; languages=@('English','Korean') }
    }
    $packagerJson = $packagerConfig | ConvertTo-Json -Depth 20
    $serializedPackagerConfig = $packagerJson | ConvertFrom-Json -Depth 20
    if ($serializedPackagerConfig.formats -isnot [array] -or
        @($serializedPackagerConfig.formats).Count -ne $packagerFormats.Count) {
        throw 'TasteGeo installer formats must serialize as a JSON array.'
    }
    Set-Content -LiteralPath $packagerConfigPath -Value $packagerJson -Encoding utf8NoBOM
    $packagerCache = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) '.cargo-packager'
    $packagerToolPaths = @(
        (Join-Path $packagerCache 'WixTools'),
        (Join-Path $packagerCache 'NSIS'),
        (Join-Path $packagerCache 'NSIS\Bin')
    ) | Where-Object { Test-Path -LiteralPath $_ -PathType Container }
    $previousPath = $env:PATH
    try {
        $env:PATH = (@($packagerToolPaths) + @($previousPath)) -join [IO.Path]::PathSeparator
        & $packager.Source --config $packagerConfigPath
        if ($LASTEXITCODE -ne 0) { throw 'TasteGeo MSI/NSIS packaging failed.' }
    }
    finally { $env:PATH = $previousPath }
    if ($InstallerFormat -in @('all', 'wix')) {
        $msi = @(Get-ChildItem -LiteralPath $installerOutput -Filter '*.msi' -File)
        if ($msi.Count -ne 1) { throw 'TasteGeo MSI output cardinality is invalid.' }
        Copy-Item -LiteralPath $msi[0].FullName -Destination $msiPath -Force
    }
    if ($InstallerFormat -in @('all', 'nsis')) {
        $nsis = @(Get-ChildItem -LiteralPath $installerOutput -Filter '*.exe' -File)
        if ($nsis.Count -ne 1) { throw 'TasteGeo NSIS output cardinality is invalid.' }
        Copy-Item -LiteralPath $nsis[0].FullName -Destination $nsisPath -Force
    }
}
finally {
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
}
Write-Output "TasteGeo Windows package prepared: $packagePath"
