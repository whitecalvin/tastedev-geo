param([switch]$SelfTest)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$matrixPath = Join-Path $root 'docs\differential-compatibility-matrix.json'
$matrix = Get-Content -LiteralPath $matrixPath -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 20

$required = @(
    'tools/test-differential-matrix.ps1',
    'tools/test-differential-case.ps1',
    'tools/test-postgis-reference-differential.ps1'
) + @(
    $matrix.cases | ForEach-Object { [string]$_.runner } | Sort-Object -Unique
)
foreach ($relative in $required) {
    $normalized = $relative.Replace('/', [IO.Path]::DirectorySeparatorChar)
    $path = Join-Path $root $normalized
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "DIFFERENTIAL_RUNNER_SOURCE_MISSING=$relative"
    }
}

$roleRunner = Get-Content -LiteralPath `
    (Join-Path $root 'tools\test-authenticated-role-differential.ps1') -Raw -Encoding UTF8
foreach ($token in @(
        'REFERENCE_READER_AUTHORIZATION', 'REFERENCE_ADMIN_AUTHORIZATION',
        'TASTEGEO_DIFF_READER_TOKEN', 'TASTEGEO_DIFF_ADMIN_TOKEN',
        'ResponseHeadersRead', 'AUTHENTICATED_ROLE_DIFFERENTIAL_CASES=10',
        'AUTHENTICATED_ROLE_DIFFERENTIAL_GATE=PASS')) {
    if (-not $roleRunner.Contains($token, [StringComparison]::Ordinal)) {
        throw "authenticated role runner omits contract: $token"
    }
}

if ($SelfTest) {
    $output = (& (Join-Path $root 'tools\test-authenticated-role-differential.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $output -notmatch 'AUTHENTICATED_ROLE_DIFFERENTIAL_SELF_TEST=PASS') {
        throw 'authenticated role differential self-test failed'
    }
    foreach ($runnerRelative in @($matrix.cases.runner | Sort-Object -Unique)) {
        if ($runnerRelative -eq 'tools/test-authenticated-role-differential.ps1') { continue }
        $runnerPath = Join-Path $root $runnerRelative.Replace(
            '/', [IO.Path]::DirectorySeparatorChar)
        & $runnerPath -SelfTest *> $null
        if ($LASTEXITCODE -ne 0) { throw "differential runner self-test failed: $runnerRelative" }
    }
    $postgisOutput = (& (Join-Path $root 'tools\test-postgis-reference-differential.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $postgisOutput -notmatch 'POSTGIS_REFERENCE_DIFFERENTIAL_SELF_TEST=PASS') {
        throw 'PostGIS reference differential self-test failed'
    }
    $postgisSource = Get-Content -LiteralPath `
        (Join-Path $root 'tools\test-postgis-reference-differential.ps1') -Raw -Encoding UTF8
    foreach ($token in @(
            'ResponseHeadersRead', 'RESULTTYPE=hits', 'REFERENCE_READER_AUTHORIZATION',
            'TASTEGEO_DIFF_READER_TOKEN', 'POSTGIS_REFERENCE_RESULT INDEX=',
            'POSTGIS_REFERENCE_FEATURE_TYPE_COUNT=', 'POSTGIS_REFERENCE_STATUS_EXACT=',
            'POSTGIS_REFERENCE_CONTENT_TYPE_EXACT=', 'POSTGIS_REFERENCE_MATCHED_EXACT=',
            'POSTGIS_REFERENCE_DIFFERENTIAL_GATE=PASS')) {
        if (-not $postgisSource.Contains($token, [StringComparison]::Ordinal)) {
            throw "PostGIS reference runner omits contract: $token"
        }
    }
    $matrixOutput = (& (Join-Path $root 'tools\test-differential-matrix.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $matrixOutput -notmatch 'DIFFERENTIAL_MATRIX_SELF_TEST=PASS') {
        throw 'differential matrix self-test failed'
    }
}

Write-Output "DIFFERENTIAL_RUNNER_SOURCE_COUNT=$($required.Count)"
Write-Output 'DIFFERENTIAL_RUNNER_SOURCE_CLOSURE_GATE=PASS'
