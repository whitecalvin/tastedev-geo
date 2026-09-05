param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root
$allowedVariables = @('GEOSERVER_DATA_DIR', 'POSTGIS_URL')

foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
    if ($line -match '^\s*(?:export\s+)?([A-Z][A-Z0-9_]*)\s*=\s*(.*)$') {
        $name = $Matches[1]
        if ($name -notin $allowedVariables) { continue }
        if (-not [string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($name, 'Process'))) { continue }
        $value = $Matches[2].Trim()
        if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
            $value = $value.Substring(1, $value.Length - 2)
        }
        [Environment]::SetEnvironmentVariable($name, $value, 'Process')
    }
}

if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable('GEOSERVER_DATA_DIR', 'Process'))) {
    throw 'GEOSERVER_DATA_DIR is missing'
}

$tests = @(
    @('config', 'tests::integration_analyzes_existing_data_dir_without_writes'),
    @('config', 'tests::integration_migrates_and_rolls_back_existing_data_dir'),
    @('catalog', 'tests::integration_imports_migrated_existing_data_dir_deterministically'),
    @('server', 'tests::integration_bootstraps_existing_data_dir_composite_capabilities')
)
foreach ($test in $tests) {
    & cargo test --manifest-path (Join-Path $rust 'Cargo.toml') -p $test[0] $test[1] -- --ignored --exact
    if ($LASTEXITCODE -ne 0) { throw "data_dir rehearsal failed: $($test[1])" }
}

Write-Output "DATA_DIR_REHEARSAL_TEST_COUNT=$($tests.Count)"
Write-Output 'DATA_DIR_REHEARSAL_GATE=PASS'
