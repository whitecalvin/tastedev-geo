$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$required = @(
    'tools\write-linux-native-package.ps1',
    'tools\verify-linux-native-package.ps1',
    'tools\write-unsigned-native-release-assembly.ps1',
    'tools\verify-unsigned-native-release-assembly.ps1'
)
foreach ($relative in $required) {
    $path=Join-Path $root $relative
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "manual assembly tool missing: $relative" }
    $text=Get-Content -LiteralPath $path -Raw -Encoding UTF8
    if ($text -match 'POSTGIS_URL|AUTHORIZATION|TOKEN|PASSWORD|GITHUB_') {
        throw "manual assembly tool consumes a prohibited environment input: $relative"
    }
}
$writer=Get-Content -LiteralPath (Join-Path $root 'tools\write-unsigned-native-release-assembly.ps1') -Raw
foreach ($token in @('tastegeo-windows-x86_64.zip','tastegeo-linux-x86_64.tar','tastegeo-source.tar',
        'unsigned-release-provenance.json','SHA256SUMS.txt','release_eligible=$false')) {
    if (-not $writer.Contains($token,[StringComparison]::Ordinal)) { throw "assembly marker missing: $token" }
}
$linux=Get-Content -LiteralPath (Join-Path $root 'tools\write-linux-native-package.ps1') -Raw
foreach ($token in @('x86_64-unknown-linux-gnu','application_input_equivalence=$true','candidate_sha256',
        'CycloneDX','binary-provenance.json',"Where-Object name -eq 'tastegeo-server'")) {
    if (-not $linux.Contains($token,[StringComparison]::Ordinal)) { throw "Linux package marker missing: $token" }
}
$windows=Get-Content -LiteralPath (Join-Path $root 'tools\write-windows-native-package.ps1') -Raw
if (-not $windows.Contains("Where-Object name -eq 'tastegeo-server'",[StringComparison]::Ordinal)) {
    throw 'Windows package writer does not select the tastegeo-server Cargo package.'
}
Write-Output 'UNSIGNED_NATIVE_RELEASE_ASSEMBLY_POLICY=PASS'
