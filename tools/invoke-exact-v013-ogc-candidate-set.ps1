[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidateRange(1, 99)] [int]$AttemptNumber,
    [Parameter(Mandatory)] [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedQualificationCommit,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$CandidateSourceCommit = '0fed47ab71a924cd43fa3e6509f0f9bcfd810401',
    [ValidatePattern('^[0-9a-f]{64}$')]
    [string]$ExpectedCandidateSha256 = 'a983967c435d2b47de0ddd580f8062f92dc3a2863c05295ca91367f9a0e897e7',
    [string]$CandidateArtifact,
    [string]$SourceBoundBuildBinding,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$runtimeRoot = Join-Path $root '.runtime'
$attempt = Join-Path $runtimeRoot "wfs20-cite-attempt-$AttemptNumber"
$project = "tastegeo-wfs20-attempt$AttemptNumber"
$container = "${project}-postgres-1"
$volume = "${project}_pg_data"
$output = Join-Path $runtimeRoot "ogc-cite-exact-v013-attempt$AttemptNumber-results"
$invocationMarker = Join-Path $runtimeRoot "exact-v013-ogc-attempt$AttemptNumber-invoked.marker"
if ([string]::IsNullOrWhiteSpace($CandidateArtifact)) {
    $CandidateArtifact = Join-Path $root 'artifacts\release\windows-x86_64\tastegeo-server.exe'
}
$combinedData = Join-Path $runtimeRoot 'ogc-cite-combined-data-8eacea7-r2'
$sfProfile = Join-Path $root 'tests\fixtures\ogc-cite-sf-postgis-profile'
$harness = Join-Path $runtimeRoot `
    'ogc-cite-harness-patches\wfs20-1.43-rfc3339-dom-lock-v3'

function Invoke-Step([string]$Script, [string[]]$Arguments) {
    & pwsh -NoProfile -File (Join-Path $PSScriptRoot $Script) @Arguments
    if ($LASTEXITCODE -ne 0) { throw "exact OGC preparation step failed: $Script" }
}

function Write-NewMarker([string]$Path) {
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes(
        [DateTime]::UtcNow.ToString('O') + "`n"
    )
    try {
        $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew,
            [IO.FileAccess]::Write, [IO.FileShare]::None)
        try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) }
        finally { $stream.Dispose() }
    } finally { [Array]::Clear($bytes, 0, $bytes.Length) }
}

$requiredScripts = @(
    'initialize-wfs20-cite-attempt-runtime.ps1',
    'materialize-ogc-cite-sf-profile.ps1',
    'prepare-wmts10-cite-attempt-data.ps1',
    'prepare-wfs20-full-applicability-data-dir.ps1',
    'prepare-wfs20-cite-runner-harness.ps1',
    'prepare-exact-v013-ogc-prebuilt-candidate.ps1',
    'start-wfs20-cite-attempt-postgis.ps1',
    'test-ogc-cite-authenticated-candidate-preflight.ps1',
    'ogc-cite-capability-inventory.ps1',
    'run-ogc-cite-candidate-set.ps1'
)
foreach ($script in $requiredScripts) {
    if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot $script) -PathType Leaf)) {
        throw "exact OGC required script is missing: $script"
    }
}
foreach ($directory in @($combinedData, $harness, $sfProfile)) {
    if (-not (Test-Path -LiteralPath $directory -PathType Container)) {
        throw 'exact OGC immutable preparation input is missing'
    }
}

if ($SelfTest) {
    [pscustomobject]@{
        schema_version = 1
        required_script_count = $requiredScripts.Count
        fixed_suite_count = 7
        zero_state_attempt_required = $true
        application_build_invocations = 0
        official_runner_invocations = 0
    } | ConvertTo-Json
    exit 0
}
if (-not $Apply) { throw 'Explicitly authorize the exact OGC candidate set with -Apply' }

$head = (& git -C $root rev-parse HEAD 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedQualificationCommit) {
    throw 'exact OGC qualification revision differs from the expected commit'
}
& git -C $root diff --quiet --exit-code HEAD --
if ($LASTEXITCODE -ne 0) { throw 'exact OGC qualification source has tracked changes' }
& git -C $root diff --cached --quiet --exit-code HEAD --
if ($LASTEXITCODE -ne 0) { throw 'exact OGC qualification source has staged changes' }

foreach ($path in @($attempt, $output, $invocationMarker)) {
    if (Test-Path -LiteralPath $path) { throw 'exact OGC attempt is not zero-state' }
}
$existingContainers = @(& docker ps -a --format '{{.Names}}' | Where-Object { $_ -ceq $container })
if ($LASTEXITCODE -ne 0 -or $existingContainers.Count -ne 0) {
    throw 'exact OGC attempt container is not zero-state'
}
$existingVolumes = @(& docker volume ls --format '{{.Name}}' | Where-Object { $_ -ceq $volume })
if ($LASTEXITCODE -ne 0 -or $existingVolumes.Count -ne 0) {
    throw 'exact OGC attempt volume is not zero-state'
}

Write-NewMarker $invocationMarker
Invoke-Step 'initialize-wfs20-cite-attempt-runtime.ps1' @(
    '-AttemptNumber', [string]$AttemptNumber, '-Apply'
)
Invoke-Step 'prepare-wmts10-cite-attempt-data.ps1' @(
    '-AttemptNumber', [string]$AttemptNumber,
    '-SourceDirectory', $combinedData,
    '-SfProfileDirectory', $sfProfile,
    '-Apply'
)
$dataDirectory = Join-Path $attempt 'official-wfs20\data_dir'
Invoke-Step 'prepare-wfs20-full-applicability-data-dir.ps1' @(
    '-DataDirectory', $dataDirectory, '-Apply'
)
Invoke-Step 'prepare-wfs20-cite-runner-harness.ps1' @(
    '-AttemptNumber', [string]$AttemptNumber,
    '-HarnessRoot', $harness,
    '-Apply'
)
$candidateAdmission = @(
    '-AttemptNumber', [string]$AttemptNumber,
    '-CandidateBinary', $CandidateArtifact,
    '-ExpectedCandidateSha256', $ExpectedCandidateSha256,
    '-ExpectedSourceCommit', $CandidateSourceCommit,
    '-ExpectedQualificationCommit', $ExpectedQualificationCommit,
    '-Apply'
)
if (-not [string]::IsNullOrWhiteSpace($SourceBoundBuildBinding)) {
    $candidateAdmission += @('-SourceBoundBuildBinding', $SourceBoundBuildBinding)
}
Invoke-Step 'prepare-exact-v013-ogc-prebuilt-candidate.ps1' $candidateAdmission
Invoke-Step 'start-wfs20-cite-attempt-postgis.ps1' @(
    '-AttemptNumber', [string]$AttemptNumber, '-Apply'
)

$fixture = Join-Path $attempt 'fixture'
$metadata = Get-Content -LiteralPath (Join-Path $fixture 'runtime-metadata.json') `
    -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
if (-not [bool]$metadata.final_database_readiness_verified -or
    [int]$metadata.final_readiness_consecutive_probes -lt 3 -or
    [string]$metadata.postgres_container -cne $container -or
    [string]$metadata.database_name -cne 'cite_wfs20') {
    throw 'exact OGC PostGIS runtime metadata is not ready'
}
$port = [int]$metadata.postgres_port
$candidate = Join-Path $attempt 'candidate\bin\tastegeo-server.exe'
$runtime = Join-Path $attempt 'official-wfs20'
$init = Join-Path $fixture '01-init-user.sh'
$evidence = Join-Path $attempt 'candidate\evidence'

Invoke-Step 'test-ogc-cite-authenticated-candidate-preflight.ps1' @(
    '-CandidateBinary', $candidate,
    '-RuntimeDirectory', $runtime,
    '-PostgisContainer', $container,
    '-DatabaseName', 'cite_wfs20',
    '-LockSchema', "tastegeo_wfs_lock_a$AttemptNumber",
    '-PostgisInitScript', $init,
    '-PostgisPort', [string]$port,
    '-Profile', 'wfs20',
    '-DiagnosticLabel', 'wfs20-preflight',
    '-ApplyLockMigration',
    '-Wfs202ExecutionProfile'
)
Write-NewMarker (Join-Path $evidence 'wfs20-authenticated-preflight.pass.marker')

Invoke-Step 'test-ogc-cite-authenticated-candidate-preflight.ps1' @(
    '-CandidateBinary', $candidate,
    '-RuntimeDirectory', $runtime,
    '-PostgisContainer', $container,
    '-DatabaseName', 'cite_wfs20',
    '-LockSchema', "tastegeo_wfs_lock_a$AttemptNumber",
    '-PostgisInitScript', $init,
    '-PostgisPort', [string]$port,
    '-Profile', 'wmts10',
    '-DiagnosticLabel', 'wmts10-preflight'
)
Write-NewMarker (Join-Path $evidence 'wmts10-authenticated-preflight.pass.marker')

$environment = Join-Path $fixture 'wfs20-candidate.env'
$runnerSources = Join-Path $attempt 'runner-sources'
$history = Join-Path $runtime 'history\feature-history.json'
$cache = Join-Path $runtime 'cache'
$state = Join-Path $runtime 'state\runtime-state.json'

Invoke-Step 'run-ogc-cite-candidate-set.ps1' @(
    '-ExpectedSourceCommit', $CandidateSourceCommit,
    '-ExpectedQualificationCommit', $ExpectedQualificationCommit,
    '-CandidateBinary', $candidate,
    '-ExpectedCandidateBinaryDigest', "sha256:$ExpectedCandidateSha256",
    '-SourcePreparationDirectory', $runnerSources,
    '-OutputDirectory', $output,
    '-EnvFile', $environment,
    '-CandidateDataDirectory', $dataDirectory,
    '-CandidateAttemptDirectory', $attempt,
    '-CandidateHistoryPath', $history,
    '-CandidateTileCacheDirectory', $cache,
    '-CandidateStatePath', $state,
    '-CandidateLockSchema', "tastegeo_wfs_lock_a$AttemptNumber",
    '-CandidateLockPrefix', 'wfs',
    '-FullApplicability',
    '-PrebuiltCandidate',
    '-StartupTimeoutSeconds', '60'
)

Write-Output 'EXACT_V013_OGC_ZERO_STATE_FIXTURE_COUNT=1'
Write-Output 'EXACT_V013_OGC_OFFICIAL_SUITE_COUNT=7'
Write-Output 'EXACT_V013_OGC_CANDIDATE_SET=PASS'
