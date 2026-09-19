$ErrorActionPreference = 'Stop'

$common = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'differential-runner-common.ps1') `
    -Raw -Encoding UTF8
$authenticated = Get-Content -LiteralPath `
    (Join-Path $PSScriptRoot 'test-authenticated-role-differential.ps1') -Raw -Encoding UTF8
$live = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'compare-live-captures.ps1') `
    -Raw -Encoding UTF8

foreach ($required in @(
        'function Get-DifferentialComparatorPath',
        'function Initialize-DifferentialComparator',
        "'tastegeo-compat-tests.exe'",
        "'tastegeo-compat-tests'",
        '-p tastegeo-compat-tests --bin tastegeo-compat-tests'
    )) {
    if (-not $common.Contains($required, [StringComparison]::Ordinal)) {
        throw "differential comparator resolver omits required contract: $required"
    }
}

foreach ($source in @($common, $authenticated)) {
    if ($source.Contains('target\debug\compat-tests.exe', [StringComparison]::Ordinal)) {
        throw 'differential runner retains the pre-rename comparator executable path'
    }
}

foreach ($required in @("'tastegeo-compat-tests.exe'", "'tastegeo-compat-tests'")) {
    if (-not $authenticated.Contains($required, [StringComparison]::Ordinal)) {
        throw "authenticated differential runner omits renamed comparator: $required"
    }
}

foreach ($required in @("'-p','tastegeo-compat-tests'", "'--bin','tastegeo-compat-tests'")) {
    if (-not $live.Contains($required, [StringComparison]::Ordinal)) {
        throw "live capture comparator omits renamed Cargo target: $required"
    }
}

if ($live.Contains("'-p','compat-tests'", [StringComparison]::Ordinal) -or
    $live.Contains("'--bin','compat-tests'", [StringComparison]::Ordinal)) {
    throw 'live capture comparator retains a pre-rename Cargo target'
}

Write-Output 'DIFFERENTIAL_COMPARATOR_PATH_POLICY_GATE=PASS'
