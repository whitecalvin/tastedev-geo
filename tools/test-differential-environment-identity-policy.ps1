$ErrorActionPreference = 'Stop'
$tools = $PSScriptRoot
$producerPath = Join-Path $tools 'write-differential-environment-identity.ps1'
$writerPath = Join-Path $tools 'write-differential-compatibility-component-evidence.ps1'

if (-not (Test-Path -LiteralPath $producerPath -PathType Leaf)) {
    throw 'differential environment identity producer is missing'
}

$producer = Get-Content -LiteralPath $producerPath -Raw
$writer = Get-Content -LiteralPath $writerPath -Raw
$producerPatterns = @(
    "schema_version = 1",
    "reference_environment_digest =",
    "postgis_fixture_digest =",
    "runner_environment_digest =",
    'secret_values_materialized\s*=\s*\$false',
    'endpoint_values_materialized\s*=\s*\$false',
    "differential environment identity output already exists",
    "Read-BoundedEnvironmentFile",
    "DUPLICATE_ENV=",
    'GetEnvironmentVariable\(\$Name, \$scope\)',
    "Test-IdentitySetting",
    'throw "\$name is invalid"',
    "DIFFERENTIAL_ENVIRONMENT_IDENTITY_SELF_TEST=PASS"
)
foreach ($pattern in $producerPatterns) {
    if ($producer -notmatch $pattern) {
        throw "differential environment identity producer omits required policy: $pattern"
    }
}

$writerPatterns = @(
    "EnvironmentIdentityManifestPath",
    "Assert-DifferentialEnvironmentIdentity",
    'environment_identity\s*=\s*\$EnvironmentIdentity',
    "differential environment identity changed during differential component assembly"
)
foreach ($pattern in $writerPatterns) {
    if ($writer -notmatch $pattern) {
        throw "differential component writer omits identity-manifest binding: $pattern"
    }
}
if ($writer -match '(?m)^\s*\[string\]\$(?:ReferenceEnvironmentDigest|PostgisFixtureDigest|RunnerEnvironmentDigest),?\s*$') {
    throw 'differential component writer still accepts unverified opaque identity arguments'
}

$output = (& $producerPath -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $output -notmatch 'DIFFERENTIAL_ENVIRONMENT_IDENTITY_SELF_TEST=PASS') {
    throw 'differential environment identity producer self-test failed'
}
if ($output.Contains('sentinel-environment-secret', [StringComparison]::Ordinal)) {
    throw 'differential environment identity producer disclosed its synthetic environment value'
}

Write-Output 'DIFFERENTIAL_ENVIRONMENT_IDENTITY_POLICY_GATE=PASS'
