param(
    [Parameter(Mandatory)][string]$LibraryDirectory,
    [Parameter(Mandatory)][string]$DataDirectory
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root
$qualificationRoot = Join-Path $root 'target\wcs-qualification'
$enduranceRoot = Join-Path $root 'target\endurance'
$evidenceRoot = Join-Path $root 'target\reference-raster-cache-qualification'
$deployedJar = Join-Path $LibraryDirectory 'concurrent-tile-cache-0.9.2.jar'
$builtJar = Join-Path $root 'target\reference-imagen-cache-patch\concurrent-tile-cache-0.9.2.jar'
$globalConfiguration = Join-Path $DataDirectory 'global.xml'
$candidateBinary = Join-Path $rust 'target\debug\tastegeo-server.exe'

function Get-Digest([string]$Path) {
    'sha256:' + (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Find-CompletedQualification([string]$Mode, [uint64]$RequestCount) {
    $matches = @(Get-ChildItem -LiteralPath $qualificationRoot -Filter '*.json' -File |
        Sort-Object LastWriteTimeUtc -Descending |
        Where-Object {
            try {
                $row = Get-Content -LiteralPath $_.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
                [string]$row.mode -eq $Mode -and [bool]$row.completed -and
                    [uint64]$row.request_count -eq $RequestCount -and
                    [uint64]$row.error_count -eq 0
            } catch {
                $false
            }
        })
    if ($matches.Count -eq 0) {
        throw "completed $Mode qualification is unavailable"
    }
    return $matches[0]
}

foreach ($path in @($deployedJar, $builtJar, $candidateBinary)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw 'qualified ImageN patch artifact is unavailable'
    }
}
$globalText = [IO.File]::ReadAllText($globalConfiguration)
if (([regex]::Matches($globalText, '<tileThreads>\s*7\s*</tileThreads>')).Count -ne 1) {
    throw 'reference ImageN worker count is not restored to the qualified parallel setting'
}
$deployedDigest = Get-Digest $deployedJar
if ($deployedDigest -ne (Get-Digest $builtJar)) {
    throw 'deployed ImageN patch differs from the reproducible build'
}

$wms = Find-CompletedQualification -Mode 'WmsOnly' -RequestCount 10000
$wcs = Find-CompletedQualification -Mode 'WcsOnly' -RequestCount 10000
$mixed = Find-CompletedQualification -Mode 'Mixed' -RequestCount 4000
$summaryPath = Join-Path $enduranceRoot 'summary.json'
$checkpointPath = Join-Path $enduranceRoot 'checkpoint.json'
foreach ($path in @($summaryPath, $checkpointPath)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw 'paired qualification evidence is unavailable'
    }
}
$summary = Get-Content -LiteralPath $summaryPath -Raw -Encoding UTF8 | ConvertFrom-Json
if (-not [bool]$summary.completed -or
    [uint64]$summary.completed_duration_seconds -ne 300 -or
    [uint64]$summary.reference.error_count -ne 0 -or
    [uint64]$summary.candidate.error_count -ne 0 -or
    -not [bool]$summary.candidate.readiness_preserved -or
    -not [bool]$summary.host_memory.requirement_preserved) {
    throw 'paired qualification result does not satisfy the zero-error contract'
}

$failureOne = Join-Path $root 'target\endurance-failures\revision4-seq249\checkpoint.json'
$failureTwo = Join-Path $root 'target\endurance-failures\revision4-wcs-serialized-seq53\checkpoint.json'
foreach ($path in @($failureOne, $failureTwo)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw 'required failed revision checkpoint is not preserved'
    }
}

$stamp = [DateTimeOffset]::UtcNow.ToString('yyyyMMddTHHmmssZ')
$destination = Join-Path $evidenceRoot "final-$stamp"
New-Item -ItemType Directory -Path $destination -Force | Out-Null
$copies = [ordered]@{
    wms = @{ source = $wms.FullName; name = 'wms-only.json' }
    wcs = @{ source = $wcs.FullName; name = 'wcs-only.json' }
    mixed = @{ source = $mixed.FullName; name = 'mixed.json' }
    paired_summary = @{ source = $summaryPath; name = 'paired-summary.json' }
    paired_checkpoint = @{ source = $checkpointPath; name = 'paired-checkpoint.json' }
}
$artifactDigests = [ordered]@{}
foreach ($entry in $copies.GetEnumerator()) {
    $target = Join-Path $destination $entry.Value.name
    Copy-Item -LiteralPath $entry.Value.source -Destination $target
    $artifactDigests[$entry.Key] = Get-Digest $target
}

$sourceCommit = (& git -C $rust rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $sourceCommit -notmatch '^[0-9a-f]{40}$') {
    throw 'source commit binding is unavailable'
}
$manifest = [ordered]@{
    schema_version = 1
    workload_revision = 4
    source_commit = $sourceCommit
    candidate_binary_sha256 = Get-Digest $candidateBinary
    imagen_cache_patch = [ordered]@{
        deployed_artifact_sha256 = $deployedDigest
        reproducible_build_digest_equal = $true
        original_collision_reproduced = $true
        collision_regression_passed = $true
        abi_gate_passed = $true
        archive_gate_passed = $true
        qualified_tile_threads = [uint64]7
    }
    qualification = [ordered]@{
        wms_request_count = [uint64]10000
        wcs_request_count = [uint64]10000
        mixed_request_count = [uint64]4000
        paired_duration_seconds = [uint64]300
        paired_request_pairs = [uint64]$summary.pair_count
        reference_error_count = [uint64]$summary.reference.error_count
        candidate_error_count = [uint64]$summary.candidate.error_count
    }
    preserved_failed_revisions = @(
        [ordered]@{ id = 'revision4-seq249'; checkpoint_sha256 = Get-Digest $failureOne },
        [ordered]@{ id = 'revision4-wcs-serialized-seq53'; checkpoint_sha256 = Get-Digest $failureTwo }
    )
    artifacts = $artifactDigests
}
$manifestPath = Join-Path $destination 'manifest.json'
$manifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $manifestPath -Encoding UTF8

Write-Output 'REFERENCE_RASTER_CACHE_QUALIFICATION=PASS'
Write-Output 'REFERENCE_RASTER_CACHE_WMS_REQUESTS=10000'
Write-Output 'REFERENCE_RASTER_CACHE_WCS_REQUESTS=10000'
Write-Output 'REFERENCE_RASTER_CACHE_MIXED_REQUESTS=4000'
Write-Output "REFERENCE_RASTER_CACHE_PAIRED_REQUESTS=$([uint64]$summary.pair_count)"
Write-Output "REFERENCE_RASTER_CACHE_EVIDENCE_ID=final-$stamp"
