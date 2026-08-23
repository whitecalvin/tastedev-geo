$ErrorActionPreference = 'Stop'

$rust = Split-Path -Parent $PSScriptRoot
$policyPath = Join-Path $rust 'docs\ogc-cite-toolchain-policy.json'
$bootstrapPath = Join-Path $PSScriptRoot 'prepare-ogc-cite-toolchain.ps1'
if (-not (Test-Path -LiteralPath $policyPath -PathType Leaf)) {
    throw 'OGC CITE toolchain policy is missing'
}
if (-not (Test-Path -LiteralPath $bootstrapPath -PathType Leaf)) {
    throw 'OGC CITE toolchain bootstrap is missing'
}
$policy = Get-Content -LiteralPath $policyPath -Raw -Encoding UTF8 | ConvertFrom-Json
if ([int]$policy.schema_version -ne 1 -or [string]$policy.maven.version -notmatch '^3\.9\.[0-9]+$' -or
    [string]$policy.maven.sha512 -notmatch '^[0-9a-f]{128}$' -or
    [string]$policy.maven.url -notmatch '^https://archive\.apache\.org/' -or
    [int]$policy.java.minimum_major -ne 17 -or [int]$policy.maven.minimum_major -ne 3 -or
    [int]$policy.maven.minimum_minor -ne 9) {
    throw 'OGC CITE toolchain policy is invalid'
}
$source = Get-Content -LiteralPath $bootstrapPath -Raw -Encoding UTF8
foreach ($pattern in @('ZipArchive', 'ExternalAttributes', 'CreateNew',
        'OGC_CITE_TOOLCHAIN_PREPARER_SELF_TEST=PASS', 'OGC_CITE_TOOLCHAIN_PREPARER_GATE=PASS')) {
    if (-not $source.Contains($pattern, [StringComparison]::Ordinal)) {
        throw "OGC CITE toolchain bootstrap omits required contract: $pattern"
    }
}
$output = (& $bootstrapPath -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or $output -notmatch 'OGC_CITE_TOOLCHAIN_PREPARER_SELF_TEST=PASS') {
    throw 'OGC CITE toolchain bootstrap self-test failed'
}
Write-Output 'OGC_CITE_TOOLCHAIN_POLICY_GATE=PASS'
