param([string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'))

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root

function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    if (-not (Test-Path -LiteralPath $EnvFile -PathType Leaf)) { return $null }
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [Regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and
                (($value[0] -eq '"' -and $value[-1] -eq '"') -or
                 ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                return $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    return $null
}

$configured = Get-Setting 'GEOPACKAGE_FIXTURE'
$source = Get-Setting 'GEOSERVER_SOURCE'
$candidates = [Collections.Generic.List[string]]::new()
if (-not [string]::IsNullOrWhiteSpace($configured)) { $candidates.Add($configured) }
if (-not [string]::IsNullOrWhiteSpace($source)) {
    $candidates.Add((Join-Path $source 'data\release\data\ne\natural_earth.gpkg'))
    $candidates.Add((Join-Path $source 'geoserver\data\release\data\ne\natural_earth.gpkg'))
}
$candidates.Add((Join-Path $root 'geoserver\geoserver\data\release\data\ne\natural_earth.gpkg'))

$fixture = $candidates |
    Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
    Select-Object -First 1
if ([string]::IsNullOrWhiteSpace($fixture)) {
    Write-Output 'GEOPACKAGE_DEPLOYMENT_FIXTURE_GATE=HOLD'
    exit 2
}

$resolvedFixture = (Resolve-Path -LiteralPath $fixture).Path
$fixtureHash = (Get-FileHash -LiteralPath $resolvedFixture -Algorithm SHA256).Hash.ToLowerInvariant()
$previous = [Environment]::GetEnvironmentVariable('GEOPACKAGE_FIXTURE', 'Process')
try {
    [Environment]::SetEnvironmentVariable('GEOPACKAGE_FIXTURE', $resolvedFixture, 'Process')
    $output = (& cargo test --manifest-path (Join-Path $rust 'Cargo.toml') -q -p tastegeo-store-geopackage `
        --all-features tests::integration_reads_existing_geopackage_without_writes `
        -- --ignored --exact 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or $output -notmatch 'test result: ok\. 1 passed; 0 failed;') {
        throw 'GeoPackage deployment fixture validation failed'
    }
} finally {
    [Environment]::SetEnvironmentVariable('GEOPACKAGE_FIXTURE', $previous, 'Process')
}

Write-Output "GEOPACKAGE_DEPLOYMENT_FIXTURE_SHA256=$fixtureHash"
Write-Output 'GEOPACKAGE_DEPLOYMENT_FIXTURE_GATE=PASS'
$global:LASTEXITCODE = 0
