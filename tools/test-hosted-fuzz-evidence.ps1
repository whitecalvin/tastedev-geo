param(
    [string]$EvidenceDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$requiredKeys = @(
    'schema_version', 'target', 'duration_limit_seconds', 'rss_limit_mb',
    'exit_code', 'coverage_edges', 'executed_units'
)
$requiredTargets = @('geometry_parsers', 'geotiff_open', 'service_parsers')

function Test-HostedFuzzWorkflowPolicy {
    $workflowPath = Join-Path (Split-Path -Parent $PSScriptRoot) '.github\workflows\ci.yml'
    if (-not (Test-Path -LiteralPath $workflowPath -PathType Leaf)) {
        throw 'hosted fuzz workflow is missing'
    }
    $workflow = Get-Content -LiteralPath $workflowPath -Raw
    if ($workflow -notmatch '(?m)^          rustup toolchain install nightly-2026-08-01 --profile minimal\r?$' -or
        $workflow -notmatch '(?m)^          cargo \+nightly-2026-08-01 install --locked cargo-fuzz --version 0\.13\.2\r?$') {
        throw 'hosted fuzz toolchain policy drift detected'
    }
}

function Test-EvidenceDirectory([string]$Directory) {
    if (-not (Test-Path -LiteralPath $Directory -PathType Container)) {
        throw 'hosted fuzz evidence directory is missing'
    }
    $files = @(Get-ChildItem -LiteralPath $Directory -Recurse -File)
    $summaries = @($files | Where-Object Extension -eq '.txt')
    if ($summaries.Count -ne 3 -or $files.Count -ne 3) {
        throw 'hosted fuzz evidence must contain exactly three summaries and no crash artifacts'
    }
    $observedTargets = @{}
    foreach ($summary in $summaries) {
        $values = @{}
        foreach ($line in Get-Content -LiteralPath $summary.FullName -Encoding UTF8) {
            if ($line -notmatch '^([a-z_]+)=([A-Za-z0-9_-]+)$') {
                throw 'hosted fuzz summary line is invalid'
            }
            $key = $Matches[1]
            if ($key -notin $requiredKeys -or $values.ContainsKey($key)) {
                throw 'hosted fuzz summary key is invalid or duplicated'
            }
            $values[$key] = $Matches[2]
        }
        if ($values.Count -ne $requiredKeys.Count -or
            @($requiredKeys | Where-Object { -not $values.ContainsKey($_) }).Count -ne 0) {
            throw 'hosted fuzz summary is incomplete'
        }
        if ($values.schema_version -ne '1' -or $values.target -notin $requiredTargets -or
            $observedTargets.ContainsKey($values.target)) {
            throw 'hosted fuzz summary metadata is invalid'
        }
        [uint64]$duration = 0
        [uint64]$rss = 0
        [uint64]$exitCode = 0
        [uint64]$coverage = 0
        [uint64]$units = 0
        if (-not [uint64]::TryParse($values.duration_limit_seconds, [ref]$duration) -or
            -not [uint64]::TryParse($values.rss_limit_mb, [ref]$rss) -or
            -not [uint64]::TryParse($values.exit_code, [ref]$exitCode) -or
            -not [uint64]::TryParse($values.coverage_edges, [ref]$coverage) -or
            -not [uint64]::TryParse($values.executed_units, [ref]$units)) {
            throw 'hosted fuzz summary numeric field is invalid'
        }
        if ($duration -lt 120 -or $duration -gt 3600 -or $rss -lt 128 -or $rss -gt 8192 -or
            $exitCode -ne 0 -or $coverage -eq 0 -or $units -eq 0) {
            throw 'hosted fuzz summary policy failed'
        }
        $observedTargets[$values.target] = $true
    }
    if (@($requiredTargets | Where-Object { -not $observedTargets.ContainsKey($_) }).Count -ne 0) {
        throw 'hosted fuzz target evidence is incomplete'
    }
}

if ($SelfTest) {
    Test-HostedFuzzWorkflowPolicy
    $temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar)
    $temporaryRoot = Join-Path $temporaryBase ("geoserver-rs-fuzz-evidence-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
    $pattern = '^' + [regex]::Escape($temporaryBase + [IO.Path]::DirectorySeparatorChar + "geoserver-rs-fuzz-evidence-$PID-") + '[0-9a-f]{32}$'
    if ([IO.Path]::GetFullPath($temporaryRoot) -notmatch $pattern) { throw 'fuzz evidence self-test root is invalid' }
    [IO.Directory]::CreateDirectory($temporaryRoot) | Out-Null
    try {
        foreach ($target in $requiredTargets) {
            @(
                'schema_version=1', "target=$target", 'duration_limit_seconds=120',
                'rss_limit_mb=2048', 'exit_code=0', 'coverage_edges=1', 'executed_units=1'
            ) | Set-Content -LiteralPath (Join-Path $temporaryRoot "$target.txt") -Encoding utf8NoBOM
        }
        Test-EvidenceDirectory $temporaryRoot
        Add-Content -LiteralPath (Join-Path $temporaryRoot 'geometry_parsers.txt') -Value 'exit_code=1' -Encoding utf8NoBOM
        $rejected = $false
        try { Test-EvidenceDirectory $temporaryRoot } catch { $rejected = $true }
        if (-not $rejected) { throw 'hosted fuzz evidence self-test accepted tampering' }
    } finally {
        $resolvedRoot = [IO.Path]::GetFullPath($temporaryRoot)
        if ($resolvedRoot -match $pattern -and [IO.Directory]::Exists($resolvedRoot)) {
            [IO.Directory]::Delete($resolvedRoot, $true)
        }
    }
    Write-Output 'HOSTED_FUZZ_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

if ([string]::IsNullOrWhiteSpace($EvidenceDirectory)) { throw 'hosted fuzz evidence directory is required' }
Test-EvidenceDirectory ([IO.Path]::GetFullPath($EvidenceDirectory))
Write-Output 'HOSTED_FUZZ_EVIDENCE_TARGET_COUNT=3'
Write-Output 'HOSTED_FUZZ_EVIDENCE_GATE=PASS'
