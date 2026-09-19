$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot

$required = @(
    'IMPLEMENTATION_PLAN.md',
    'IMPLEMENTATION_STATUS.md',
    'RELEASE_READINESS.md',
    'docs\adr\0482-release-readiness-rebaseline.md'
)
foreach ($relative in $required) {
    $path = Join-Path $rust $relative
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "release readiness source is missing: $relative"
    }
    $item = Get-Item -LiteralPath $path -Force
    if ($item.LinkType -or $item.Length -le 0 -or $item.Length -gt 1MB) {
        throw "release readiness source is invalid: $relative"
    }
}

$plan = Get-Content -LiteralPath (Join-Path $rust 'IMPLEMENTATION_PLAN.md') -Raw
$status = Get-Content -LiteralPath (Join-Path $rust 'IMPLEMENTATION_STATUS.md') -Raw
$readiness = Get-Content -LiteralPath (Join-Path $rust 'RELEASE_READINESS.md') -Raw
foreach ($token in @('evidence assembly', 'PostGIS', '86,400-second', 'nine signed component')) {
    if (-not $plan.Contains($token, [StringComparison]::OrdinalIgnoreCase)) {
        throw "implementation plan omits a release dependency: $token"
    }
}
foreach ($token in @('not_verified', 'FUZZ-002', 'DIST-001', 'FFI-001',
        '17,880', 'release_evidence=false')) {
    if (-not $status.Contains($token, [StringComparison]::Ordinal)) {
        throw "implementation status omits inspected HOLD evidence: $token"
    }
}
$releaseHoldRows = @([regex]::Matches($readiness, '(?m)^\| [^|]+ \| (?:HOLD|PARTIAL) \|'))
$localPassRows = @([regex]::Matches($readiness, '(?m)^\| [^|]+ \| PASS \(local\) \|'))
$deferredRows = @([regex]::Matches($readiness, '(?m)^\| [^|]+ \| DEFERRED \|'))
$previewEndurance = '| REVISION-4-ENDURANCE | HOLD |'
if ($releaseHoldRows.Count -ne 5 -or $localPassRows.Count -ne 5 -or
    $deferredRows.Count -ne 1 -or
    -not $readiness.Contains('| WINDOWS-NATIVE-RUNTIME | PASS (local) |',
        [StringComparison]::Ordinal) -or
    -not $readiness.Contains($previewEndurance, [StringComparison]::Ordinal) -or
    -not $readiness.Contains('release_evidence=false', [StringComparison]::Ordinal) -or
    -not $readiness.Contains('FINAL_ACCEPTANCE_REPORT.md', [StringComparison]::Ordinal)) {
    throw 'release readiness does not preserve five local PASS, five HOLD and one deferred profile'
}

$security = Get-Content -LiteralPath (Join-Path $rust 'docs\security-attack-matrix.json') `
    -Raw | ConvertFrom-Json -Depth 50
$pending = @($security.cases | Where-Object status -Match 'pending|hold|blocked' |
    ForEach-Object id | Sort-Object)
if ($pending.Count -ne 3 -or
    ($pending -join ',') -cne 'DIST-001,FFI-001,FUZZ-002') {
    throw 'release readiness security HOLD set changed without a status update'
}
$ogc = Get-Content -LiteralPath (Join-Path $rust 'docs\ogc-cite-evidence.template.json') `
    -Raw | ConvertFrom-Json -Depth 50
if ([string]$ogc.runner_attestation.signature_verification -cne 'not_verified') {
    throw 'release readiness OGC signature state changed without a status update'
}
if (Test-Path -LiteralPath (Join-Path $rust 'FINAL_ACCEPTANCE_REPORT.md')) {
    throw 'final acceptance report exists while release readiness remains HOLD'
}

Write-Output 'RELEASE_READINESS_REBASELINE_GATE=PASS'
