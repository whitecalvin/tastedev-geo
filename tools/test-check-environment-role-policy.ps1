$ErrorActionPreference = 'Stop'

$checkerPath = Join-Path $PSScriptRoot 'check-environment.ps1'
$body = Get-Content -Raw -LiteralPath $checkerPath
$requiredRoles = @(
    'REFERENCE_READER_AUTHORIZATION',
    'REFERENCE_ADMIN_AUTHORIZATION',
    'TASTEGEO_DIFF_READER_TOKEN',
    'TASTEGEO_DIFF_ADMIN_TOKEN'
)

foreach ($name in $requiredRoles) {
    if (-not $body.Contains("'$name'")) {
        throw "environment checker omits required role variable: $name"
    }
}

foreach ($marker in @(
        'ROLE_REFERENCE_IDENTITIES_DISTINCT=',
        'ROLE_CANDIDATE_IDENTITIES_DISTINCT='
    )) {
    if (-not $body.Contains($marker)) {
        throw 'environment checker omits a non-sensitive role identity marker'
    }
}

if ($body -match 'Write-(?:Output|Host).*(?:Get-Setting|REFERENCE_READER_AUTHORIZATION\]|TASTEGEO_DIFF_READER_TOKEN\])') {
    throw 'environment checker may disclose a role credential value'
}

Write-Output "ENVIRONMENT_ROLE_POLICY_COUNT=$($requiredRoles.Count)"
Write-Output 'ENVIRONMENT_ROLE_POLICY_GATE=PASS'
