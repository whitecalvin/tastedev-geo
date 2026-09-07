$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$writer = Join-Path $PSScriptRoot 'write-windows-native-package.ps1'
if (-not (Test-Path -LiteralPath $writer -PathType Leaf)) {
    throw 'Windows native package writer is missing'
}
$text = Get-Content -LiteralPath $writer -Raw -Encoding UTF8
foreach ($required in @(
        "git -C `$rust archive",
        '--locked --release --all-features',
        'x86_64-pc-windows-msvc',
        'CycloneDX',
        'dependency-inventory.json',
        'runtime-dependencies.json',
        'libunwind.dll',
        'LLVM toolchain adjacent to clang.exe used for the build',
        'sbom.cdx.json',
        'verify-windows-native-package.ps1',
        'native-package-manifest.json',
        'source_archive_sha256',
        'release_eligible = $false',
        '[IO.FileMode]::CreateNew')) {
    if (-not $text.Contains($required, [StringComparison]::Ordinal)) {
        throw "native package policy marker missing: $required"
    }
}
if ($text -match 'POSTGIS_URL|AUTHORIZATION|TOKEN|PASSWORD') {
    throw 'native package writer must not consume runtime secrets'
}
$profile = Get-Content -LiteralPath (Join-Path $rust 'docs\native-release-profile.json') `
    -Raw -Encoding UTF8 | ConvertFrom-Json
$supply = $profile.required_gates | Where-Object id -eq 'NATIVE-SUPPLY-CHAIN'
foreach ($requirement in @('cargo-lock', 'sbom', 'dependency-inventory', 'source-binary-binding')) {
    if ($requirement -notin $supply.requires) { throw "native supply-chain requirement missing: $requirement" }
}
Write-Output 'WINDOWS_NATIVE_PACKAGE_POLICY=PASS'
