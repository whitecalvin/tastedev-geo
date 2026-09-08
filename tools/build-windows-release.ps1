[CmdletBinding()]
param(
    [switch]$SkipQuality,
    [switch]$PrepareExecutableOnly,
    [switch]$UsePreparedExecutable,
    [switch]$Plan
)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$manifestPath = Join-Path $root 'crates\server\Cargo.toml'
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

if ($PrepareExecutableOnly -and $UsePreparedExecutable) {
    throw 'PrepareExecutableOnly and UsePreparedExecutable cannot be combined.'
}
Write-Output "TasteGeo Windows x64 release $version"
Write-Output 'Authenticode: local Azure Artifact Signing'
Write-Output "Package: $packageName"
if ($Plan) {
    Write-Output 'Plan only: no Rust gate, build, signing, or package output was changed.'
    exit 0
}
if (-not $IsWindows -or -not [Environment]::Is64BitOperatingSystem) {
    throw 'TasteGeo Windows release requires a 64-bit Windows host.'
}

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
    & $env:CARGO build --locked --release --all-features -p server --bin server
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Windows release build failed.' }
    $built = Join-Path $root 'target\release\server.exe'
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
}
finally {
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
}
Write-Output "TasteGeo Windows package prepared: $packagePath"
