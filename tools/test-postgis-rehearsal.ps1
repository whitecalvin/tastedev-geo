param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [switch]$RequireRelationEvidence
)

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

$previousConnection = [Environment]::GetEnvironmentVariable('POSTGIS_URL', 'Process')
$connection = Get-Setting 'POSTGIS_URL'
if ([string]::IsNullOrWhiteSpace($connection)) { throw 'POSTGIS_URL is missing' }
if ($connection -notmatch '(?i)(?:[?&\s]sslmode=)') {
    if ($connection -match '(?i)^postgres(?:ql)?://') {
        $builder = [UriBuilder]::new($connection)
        $builder.Query = if ([string]::IsNullOrEmpty($builder.Query)) {
            'sslmode=disable'
        } else {
            $builder.Query.TrimStart('?') + '&sslmode=disable'
        }
        $connection = $builder.Uri.AbsoluteUri
    } else {
        $connection += ' sslmode=disable'
    }
    Write-Output 'POSTGIS_TRANSPORT_POLICY=EXPLICIT_CLEARTEXT_TEST'
}
[Environment]::SetEnvironmentVariable('POSTGIS_URL', $connection, 'Process')
$fixtureSchema = "a_geoserver_rs_$PID"
$fixtureTable = 'a_relation_contract'
$fixtureCreated = $false

$relationCases = @(
    [pscustomobject]@{ id = 'PG-READ-001'; crate = 'store-postgis'; test = 'tests::integration_discovers_and_streams_postgis_without_writes' },
    [pscustomobject]@{ id = 'PG-ROUTE-001'; crate = 'server'; test = 'tests::integration_assembles_two_public_routes_for_named_postgis_relation' }
)
$isolatedCases = @(
    [pscustomobject]@{ id = 'PG-FUNC-001'; crate = 'store-postgis'; test = 'tests::integration_postgis_unicode_string_functions_match_in_memory_core_profile' },
    [pscustomobject]@{ id = 'PG-WFS-001'; crate = 'store-postgis'; test = 'tests::integration_postgis_streams_through_wfs_formats_without_persisting' },
    [pscustomobject]@{ id = 'PG-INSERT-001'; crate = 'store-postgis'; test = 'tests::integration_postgis_generated_insert_returns_id_and_rolls_back' },
    [pscustomobject]@{ id = 'PG-FAULT-001'; crate = 'store-postgis'; test = 'tests::integration_postgis_classifies_deadlock_and_cancels_mid_statement' },
    [pscustomobject]@{ id = 'PG-LOCK-001'; crate = 'lock-postgis'; test = 'tests::integration_postgis_temp_tables_enforce_all_some_refresh_release_and_expiry' }
)

try {
    & cargo run --manifest-path (Join-Path $rust 'Cargo.toml') -q -p tastegeo-store-postgis --bin postgis-fixture -- create $fixtureSchema $fixtureTable
    if ($LASTEXITCODE -ne 0) { throw 'PostGIS fixture creation failed' }
    $fixtureCreated = $true

    foreach ($case in $isolatedCases) {
        $output = (& cargo test --manifest-path (Join-Path $rust 'Cargo.toml') -q -p $case.crate --all-features $case.test -- --ignored --exact 2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or $output -notmatch 'test result: ok\. 1 passed; 0 failed;') {
            throw "PostGIS rehearsal case failed: $($case.id)"
        }
        Write-Output "POSTGIS_CASE $($case.id) PASS"
    }

    $relationPassed = 0
    foreach ($case in $relationCases) {
        $output = (& cargo test --manifest-path (Join-Path $rust 'Cargo.toml') -q -p $case.crate --all-features $case.test -- --ignored --exact 2>&1 | Out-String)
        if ($LASTEXITCODE -eq 0 -and $output -match 'test result: ok\. 1 passed; 0 failed;') {
            $relationPassed++
            Write-Output "POSTGIS_CASE $($case.id) PASS"
        } else {
            Write-Output "POSTGIS_CASE $($case.id) HOLD"
        }
    }

    Write-Output "POSTGIS_ISOLATED_CASES_PASS=$($isolatedCases.Count)"
    Write-Output "POSTGIS_RELATION_CASES_PASS=$relationPassed"
    Write-Output "POSTGIS_RELATION_CASES_HOLD=$($relationCases.Count - $relationPassed)"
    if ($relationPassed -eq $relationCases.Count) {
        Write-Output 'POSTGIS_REHEARSAL_GATE=PASS'
    } else {
        Write-Output 'POSTGIS_REHEARSAL_GATE=HOLD'
        if ($RequireRelationEvidence) { throw 'PostGIS relation evidence is incomplete' }
    }
} finally {
    try {
        if ($fixtureCreated) {
            & cargo run --manifest-path (Join-Path $rust 'Cargo.toml') -q -p tastegeo-store-postgis --bin postgis-fixture -- drop $fixtureSchema $fixtureTable
            if ($LASTEXITCODE -ne 0) { throw 'PostGIS fixture cleanup failed' }
        }
    } finally {
        [Environment]::SetEnvironmentVariable('POSTGIS_URL', $previousConnection, 'Process')
    }
}
$global:LASTEXITCODE = 0
