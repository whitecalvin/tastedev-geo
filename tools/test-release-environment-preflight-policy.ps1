$ErrorActionPreference = 'Stop'
$preflight = Join-Path $PSScriptRoot 'test-release-environment-preflight.ps1'
if (-not (Test-Path -LiteralPath $preflight -PathType Leaf)) {
    throw 'release environment preflight is missing'
}

$source = Get-Content -LiteralPath $preflight -Raw -Encoding UTF8
foreach ($token in @(
        "'differential'", "'ogc-verification'", "'component-verification'", "'all'",
        'REFERENCE_READER_AUTHORIZATION', 'REFERENCE_ADMIN_AUTHORIZATION', 'POSTGIS_URL',
        'TASTEGEO_OGC_CITE_SSH_PUBLIC_KEY_PATH', 'TASTEGEO_COMPONENT_SSH_PUBLIC_KEY_PATH',
        'TASTEGEO_OGC_CITE_SSH_PRINCIPAL', 'TASTEGEO_COMPONENT_SSH_PRINCIPAL',
        'AllowAutoRedirect = $false', 'ResponseHeadersRead', 'RedirectStandardError = $true',
        'ConvertFrom-PostgisUrl', 'PGPASSWORD', 'ProcessStartInfo',
        'WaitForExit(15000)', 'Kill($true)', 'Test-ConnectivityDecision', 'exit 4',
        'RELEASE_ENVIRONMENT_PREFLIGHT=PASS')) {
    if (-not $source.Contains($token, [StringComparison]::Ordinal)) {
        throw "release environment preflight omits contract: $token"
    }
}
foreach ($forbidden in @('Write-Output $value', 'Write-Host $value', 'throw $_')) {
    if ($source.Contains($forbidden, [StringComparison]::Ordinal)) {
        throw "release environment preflight may disclose a setting: $forbidden"
    }
}
if ($source -match '&\s+\$psql\.Source\s+\$Connection') {
    throw 'release environment preflight exposes POSTGIS_URL in the psql process arguments'
}
if ($source.Contains('[Environment]::SetEnvironmentVariable', [StringComparison]::Ordinal)) {
    throw 'release environment preflight mutates the parent process environment for psql'
}

$output = (& $preflight -SelfTest 2>&1 | Out-String)
if ($output -notmatch 'RELEASE_ENVIRONMENT_PREFLIGHT_SELF_TEST=PASS') {
    throw 'release environment preflight self-test failed'
}
if ($output -notmatch 'RELEASE_ENVIRONMENT_CONNECTIVITY_DECISION_SELF_TEST=PASS') {
    throw 'release environment preflight connectivity decision self-test failed'
}
if ($output.Contains('never-print-this-secret-value', [StringComparison]::Ordinal)) {
    throw 'release environment preflight self-test disclosed its synthetic secret'
}

Write-Output 'RELEASE_ENVIRONMENT_PREFLIGHT_POLICY_GATE=PASS'
