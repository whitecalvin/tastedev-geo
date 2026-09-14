param(
    [ValidateRange(10, 86400)][int]$DurationSeconds = 60,
    [ValidateRange(50, 60000)][int]$PacingMilliseconds = 250,
    [ValidateRange(1, 3600)][int]$CheckpointSeconds = 10,
    [ValidateRange(0, 86400)][int]$PauseAfterSeconds = 0,
    [ValidateRange(1024, 65535)][int]$Port = 18099,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [ValidateRange(1, 100)][int]$MaxConsecutiveReferenceFailures = 3,
    [ValidateRange(0, 100)][int]$MaximumReferenceErrors = 0,
    [ValidateRange(0, 100)][int]$MaximumCandidateErrors = 0,
    [ValidateRange(0, 1048576)][int]$MinimumStartFreeMemoryMiB = 0,
    [ValidateRange(0, 1048576)][int]$MinimumFreeMemoryMiB = 0,
    [ValidateRange(0, 10000000)][int]$InjectedReferenceTransportFailureAtPair = 0,
    [switch]$ResumeFromCheckpoint,
    [switch]$SkipBuild,
    [string]$QualificationManifest = '',
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')
. (Join-Path $PSScriptRoot 'endurance-qualification-binding.ps1')
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root
$evidence = Join-Path $root 'target\endurance'
$checkpointPath = Join-Path $evidence 'checkpoint.json'
$summaryPath = Join-Path $evidence 'summary.json'
$workloadRevision = 4
$maximumSamplesPerServer = 10000000

function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [Regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                return $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    return $null
}

function Get-ResponseByteCount([object]$Content) {
    if ($Content -is [byte[]]) { return [uint64]$Content.Length }
    return [uint64][Text.Encoding]::UTF8.GetByteCount([string]$Content)
}

function Get-BaseMediaType([object]$Response) {
    $mediaType = ([string]$Response.Headers['Content-Type']).Split(';')[0].Trim().ToLowerInvariant()
    if ($mediaType.Length -gt 127 -or
        $mediaType -notmatch '^[a-z0-9!#$&^_.+-]+/[a-z0-9!#$&^_.+-]+$') {
        return 'invalid'
    }
    return $mediaType
}

function Get-ResponseDigest([object]$Content) {
    [byte[]]$bytes = if ($Content -is [byte[]]) {
        $Content
    } else {
        [Text.Encoding]::UTF8.GetBytes([string]$Content)
    }
    return 'sha256:' + [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
}

function Get-FreePhysicalMemoryMiB {
    try {
        $operatingSystem = Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
        [uint64]$freeMemoryMiB = [Math]::Floor([double]$operatingSystem.FreePhysicalMemory / 1024.0)
    } catch {
        throw 'host free-memory measurement is unavailable'
    }
    if ($freeMemoryMiB -eq 0) { throw 'host free-memory measurement is invalid' }
    return $freeMemoryMiB
}

foreach ($name in 'REFERENCE_URL','GEOSERVER_DATA_DIR','POSTGIS_URL') {
    $value = Get-Setting $name
    if ([string]::IsNullOrWhiteSpace($value)) { throw "$name is missing" }
    [Environment]::SetEnvironmentVariable($name, $value, 'Process')
}

$serverBinary = Join-Path $rust 'target\debug\tastegeo-server.exe'
if ($SkipBuild) {
    if (-not (Test-Path -LiteralPath $serverBinary -PathType Leaf)) {
        throw 'prebuilt endurance server is unavailable'
    }
} else {
    & cargo build --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-server --quiet
    if ($LASTEXITCODE -ne 0) { throw 'endurance build failed' }
}

$qualificationBinding = $null
if ($DurationSeconds -eq 86400 -or -not [string]::IsNullOrWhiteSpace($QualificationManifest)) {
    if ([string]::IsNullOrWhiteSpace($QualificationManifest)) {
        $latestQualification = Get-ChildItem `
            -LiteralPath (Join-Path $root 'target\reference-raster-cache-qualification') `
            -Directory -Filter 'final-*' | Sort-Object Name -Descending | Select-Object -First 1
        if ($null -eq $latestQualification) { throw 'endurance qualification manifest is unavailable' }
        $QualificationManifest = Join-Path $latestQualification.FullName 'manifest.json'
    }
    $sourceCommit = (& git -C $rust rev-parse HEAD).Trim()
    if ($LASTEXITCODE -ne 0 -or $sourceCommit -notmatch '^[0-9a-f]{40}$') {
        throw 'endurance source commit binding is unavailable'
    }
    $qualificationBinding = Get-EnduranceQualificationBinding `
        -ManifestPath $QualificationManifest -CandidateBinary $serverBinary `
        -CurrentSourceCommit $sourceCommit
}

[uint64]$freeMemoryAtStartMiB = Get-FreePhysicalMemoryMiB
if ($MinimumStartFreeMemoryMiB -gt 0 -and $freeMemoryAtStartMiB -lt [uint64]$MinimumStartFreeMemoryMiB) {
    throw 'host free memory is below the endurance fresh-start minimum'
}
if ($MinimumFreeMemoryMiB -gt 0 -and $freeMemoryAtStartMiB -lt [uint64]$MinimumFreeMemoryMiB) {
    throw 'host free memory is below the endurance preflight minimum'
}
[uint64]$freeMemoryCurrentMiB = $freeMemoryAtStartMiB
[uint64]$freeMemoryMinimumMiB = $freeMemoryAtStartMiB
$memoryRequirementPreserved = $true

New-Item -ItemType Directory -Path $evidence -Force | Out-Null
if (-not $ResumeFromCheckpoint) {
    Remove-Item -LiteralPath $checkpointPath,$summaryPath -Force -ErrorAction SilentlyContinue
}
$candidateBase = "http://127.0.0.1:$Port"
$temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar)
$cacheRoot = [IO.Path]::GetFullPath((Join-Path $temporaryBase ("geoserver-rs-endurance-cache-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))))
$dataDirRoot = [IO.Path]::GetFullPath((Get-Setting 'GEOSERVER_DATA_DIR')).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar)
$separator = [IO.Path]::DirectorySeparatorChar
if (-not $cacheRoot.StartsWith("$temporaryBase$separator", [StringComparison]::OrdinalIgnoreCase) -or
    $cacheRoot.StartsWith("$dataDirRoot$separator", [StringComparison]::OrdinalIgnoreCase)) {
    throw 'temporary cache root is outside the isolated boundary'
}
New-Item -ItemType Directory -Path $cacheRoot | Out-Null

$workloads = @(
    [ordered]@{ name = 'WMS-GetMap'; path = '/wms'; query = 'SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=nurc%3AImg_Sample&STYLES=raster&CRS=EPSG%3A3857&BBOX=-20037508.342789244%2C-20037508.342789244%2C20037508.342789244%2C20037508.342789244&WIDTH=256&HEIGHT=256&FORMAT=image%2Fpng&TRANSPARENT=TRUE'; media = 'image/png' },
    [ordered]@{ name = 'WFS-GetFeature'; path = '/wfs'; query = 'SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=sf%3Aroads&COUNT=3&OUTPUTFORMAT=application%2Fjson'; media = 'application/json' },
    [ordered]@{ name = 'WMTS-GetTile'; path = '/gwc/service/wmts'; query = 'SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=nurc%3AImg_Sample&STYLE=raster&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0'; media = 'image/png' },
    [ordered]@{ name = 'WCS-GetCoverage'; path = '/wcs'; query = 'SERVICE=WCS&REQUEST=GetCoverage&VERSION=2.0.1&COVERAGEID=nurc__Img_Sample&FORMAT=image%2Ftiff%3Bapplication%3Dgeotiff&SCALEFACTOR=0.5'; media = 'image/tiff' }
)
$workloadStats = [ordered]@{}
foreach ($workload in $workloads) {
    $workloadStats[$workload.name] = [pscustomobject][ordered]@{
        id = $workload.name
        pair_count = [uint64]0
        reference_error_count = [uint64]0
        candidate_error_count = [uint64]0
        reference_status_error_count = [uint64]0
        reference_media_error_count = [uint64]0
        reference_transport_error_count = [uint64]0
        candidate_status_error_count = [uint64]0
        candidate_media_error_count = [uint64]0
        candidate_transport_error_count = [uint64]0
        reference_last_error_kind = $null
        reference_last_error_status_code = $null
        reference_last_error_media_type = $null
        reference_last_error_body_sha256 = $null
        candidate_last_error_kind = $null
        candidate_last_error_status_code = $null
        candidate_last_error_media_type = $null
        candidate_last_error_body_sha256 = $null
    }
}

function Assert-WorkloadErrorCategories([object]$Row) {
    [uint64]$referenceClassified = [uint64]$Row.reference_status_error_count +
        [uint64]$Row.reference_media_error_count + [uint64]$Row.reference_transport_error_count
    [uint64]$candidateClassified = [uint64]$Row.candidate_status_error_count +
        [uint64]$Row.candidate_media_error_count + [uint64]$Row.candidate_transport_error_count
    if ($referenceClassified -ne [uint64]$Row.reference_error_count -or
        $candidateClassified -ne [uint64]$Row.candidate_error_count) {
        throw 'endurance workload error categories are inconsistent'
    }
    foreach ($side in 'reference','candidate') {
        [uint64]$errorCount = [uint64]$Row.("${side}_error_count")
        $kind = $Row.("${side}_last_error_kind")
        $status = $Row.("${side}_last_error_status_code")
        $media = $Row.("${side}_last_error_media_type")
        $digest = $Row.("${side}_last_error_body_sha256")
        if ($errorCount -eq 0) {
            if ($null -ne $kind -or $null -ne $status -or $null -ne $media -or $null -ne $digest) {
                throw 'endurance workload contains unexpected last-error evidence'
            }
        } elseif ($kind -eq 'transport') {
            if ([uint64]$Row.("${side}_transport_error_count") -eq 0 -or
                $null -ne $status -or $null -ne $media -or $null -ne $digest) {
                throw 'endurance transport error evidence is invalid'
            }
        } elseif ($kind -in @('status','media')) {
            $categoryCount = [uint64]$Row.("${side}_${kind}_error_count")
            if ($null -eq $status -or [int]$status -lt 100 -or [int]$status -gt 599 -or
                $categoryCount -eq 0 -or
                ([string]$media -ne 'invalid' -and
                    [string]$media -notmatch '^[a-z0-9!#$&^_.+-]+/[a-z0-9!#$&^_.+-]+$') -or
                [string]$digest -notmatch '^sha256:[0-9a-f]{64}$') {
                throw 'endurance response error evidence is invalid'
            }
        } else {
            throw 'endurance workload last-error kind is invalid'
        }
    }
}

[uint64]$completedBeforeSeconds = 0
[uint64]$checkpointSequence = 0
[uint64]$candidateProcessStarts = 1
[uint64]$pairCount = 0
[uint64]$referenceErrors = 0
[uint64]$candidateErrors = 0
[uint64]$referenceBytes = 0
[uint64]$candidateBytes = 0
[uint64]$consecutiveReferenceFailures = 0
$referenceLatencies = [System.Collections.Generic.List[uint64]]::new()
$candidateLatencies = [System.Collections.Generic.List[uint64]]::new()
[uint64]$rssStart = 0
[uint64]$rssPeak = 0

if ($ResumeFromCheckpoint) {
    if ($InjectedReferenceTransportFailureAtPair -gt 0) {
        throw 'injected reference failure cannot be resumed'
    }
    if (-not (Test-Path -LiteralPath $checkpointPath -PathType Leaf)) { throw 'endurance checkpoint is missing' }
    $previous = Get-Content -LiteralPath $checkpointPath -Raw | ConvertFrom-Json
    if ($previous.schema_version -ne 1 -or $previous.workload_revision -ne $workloadRevision -or
        $previous.requested_duration_seconds -ne $DurationSeconds -or
        $previous.pacing_milliseconds -ne $PacingMilliseconds -or
        $previous.max_consecutive_reference_failures -ne $MaxConsecutiveReferenceFailures -or
        $previous.maximum_reference_errors -ne $MaximumReferenceErrors -or
        $previous.maximum_candidate_errors -ne $MaximumCandidateErrors -or
        $previous.host_memory.minimum_start_required_mib -ne $MinimumStartFreeMemoryMiB -or
        $previous.host_memory.minimum_required_mib -ne $MinimumFreeMemoryMiB -or
        (($null -eq $qualificationBinding) -ne ($null -eq $previous.source_binding)) -or
        $previous.host_memory.requirement_preserved -ne $true -or
        $previous.completed) {
        throw 'endurance checkpoint is incompatible with this run'
    }
    if ($null -ne $qualificationBinding -and
        ($previous.source_binding.schema_version -ne $qualificationBinding.Evidence.schema_version -or
            $previous.source_binding.workload_revision -ne $qualificationBinding.Evidence.workload_revision -or
            $previous.source_binding.qualification_manifest_sha256 -ne $qualificationBinding.Evidence.qualification_manifest_sha256 -or
            $previous.source_binding.source_commit -ne $qualificationBinding.Evidence.source_commit -or
            $previous.source_binding.candidate_binary_sha256 -ne $qualificationBinding.Evidence.candidate_binary_sha256 -or
            $previous.source_binding.imagen_cache_patch_sha256 -ne $qualificationBinding.Evidence.imagen_cache_patch_sha256 -or
            $previous.source_binding.qualification_artifact_count -ne $qualificationBinding.Evidence.qualification_artifact_count)) {
        throw 'endurance checkpoint source binding is incompatible with this run'
    }
    if ($previous.host_memory.free_memory_at_start_mib -isnot [long] -or
        $previous.host_memory.free_memory_current_mib -isnot [long] -or
        $previous.host_memory.free_memory_minimum_mib -isnot [long] -or
        $previous.host_memory.free_memory_at_start_mib -le 0 -or
        $previous.host_memory.free_memory_current_mib -le 0 -or
        $previous.host_memory.free_memory_minimum_mib -le 0 -or
        $previous.host_memory.free_memory_minimum_mib -gt $previous.host_memory.free_memory_at_start_mib -or
        $previous.host_memory.free_memory_minimum_mib -gt $previous.host_memory.free_memory_current_mib) {
        throw 'endurance checkpoint host-memory evidence is invalid'
    }
    $freeMemoryAtStartMiB = [uint64]$previous.host_memory.free_memory_at_start_mib
    $freeMemoryMinimumMiB = [Math]::Min(
        [uint64]$previous.host_memory.free_memory_minimum_mib,
        $freeMemoryCurrentMiB)
    $completedBeforeSeconds = [uint64]$previous.completed_duration_seconds
    $checkpointSequence = [uint64]$previous.checkpoint_sequence
    $candidateProcessStarts = [uint64]$previous.candidate_process_starts + 1
    $pairCount = [uint64]$previous.pair_count
    $referenceErrors = [uint64]$previous.reference.error_count
    $candidateErrors = [uint64]$previous.candidate.error_count
    $referenceBytes = [uint64]$previous.reference.response_bytes
    $candidateBytes = [uint64]$previous.candidate.response_bytes
    $consecutiveReferenceFailures = [uint64]$previous.consecutive_reference_failures
    foreach ($latency in @($previous.reference.latency_microseconds)) {
        $referenceLatencies.Add([uint64]$latency)
    }
    foreach ($latency in @($previous.candidate.latency_microseconds)) {
        $candidateLatencies.Add([uint64]$latency)
    }
    $rssStart = [uint64]$previous.candidate.rss_start_bytes
    $rssPeak = [uint64]$previous.candidate.rss_peak_bytes
    if (@($previous.workloads).Count -ne $workloads.Count) { throw 'endurance workload checkpoint is incomplete' }
    foreach ($row in $previous.workloads) {
        if (-not $workloadStats.Contains([string]$row.id)) { throw 'endurance workload checkpoint is invalid' }
        $workloadStats[[string]$row.id].pair_count = [uint64]$row.pair_count
        $workloadStats[[string]$row.id].reference_error_count = [uint64]$row.reference_error_count
        $workloadStats[[string]$row.id].candidate_error_count = [uint64]$row.candidate_error_count
        $workloadStats[[string]$row.id].reference_status_error_count = [uint64]$row.reference_status_error_count
        $workloadStats[[string]$row.id].reference_media_error_count = [uint64]$row.reference_media_error_count
        $workloadStats[[string]$row.id].reference_transport_error_count = [uint64]$row.reference_transport_error_count
        $workloadStats[[string]$row.id].candidate_status_error_count = [uint64]$row.candidate_status_error_count
        $workloadStats[[string]$row.id].candidate_media_error_count = [uint64]$row.candidate_media_error_count
        $workloadStats[[string]$row.id].candidate_transport_error_count = [uint64]$row.candidate_transport_error_count
        $workloadStats[[string]$row.id].reference_last_error_kind = $row.reference_last_error_kind
        $workloadStats[[string]$row.id].reference_last_error_status_code = $row.reference_last_error_status_code
        $workloadStats[[string]$row.id].reference_last_error_media_type = $row.reference_last_error_media_type
        $workloadStats[[string]$row.id].reference_last_error_body_sha256 = $row.reference_last_error_body_sha256
        $workloadStats[[string]$row.id].candidate_last_error_kind = $row.candidate_last_error_kind
        $workloadStats[[string]$row.id].candidate_last_error_status_code = $row.candidate_last_error_status_code
        $workloadStats[[string]$row.id].candidate_last_error_media_type = $row.candidate_last_error_media_type
        $workloadStats[[string]$row.id].candidate_last_error_body_sha256 = $row.candidate_last_error_body_sha256
    }
    [uint64]$resumedPairs = 0
    [uint64]$resumedReferenceErrors = 0
    [uint64]$resumedCandidateErrors = 0
    foreach ($row in $workloadStats.Values) {
        if ([uint64]$row.reference_error_count -gt [uint64]$row.pair_count -or
            [uint64]$row.candidate_error_count -gt [uint64]$row.pair_count) {
            throw 'endurance workload error count exceeds pair count'
        }
        Assert-WorkloadErrorCategories $row
        $resumedPairs += [uint64]$row.pair_count
        $resumedReferenceErrors += [uint64]$row.reference_error_count
        $resumedCandidateErrors += [uint64]$row.candidate_error_count
    }
    if ($resumedPairs -ne $pairCount -or $resumedReferenceErrors -ne $referenceErrors -or
        $resumedCandidateErrors -ne $candidateErrors) {
        throw 'endurance checkpoint aggregates are inconsistent'
    }
    if ([uint64]$referenceLatencies.Count -ne $pairCount -or
        [uint64]$candidateLatencies.Count -ne $pairCount -or
        $referenceLatencies.Count -gt $maximumSamplesPerServer -or
        $candidateLatencies.Count -gt $maximumSamplesPerServer) {
        throw 'endurance checkpoint sample cardinality is inconsistent'
    }
    if ($pairCount -gt 0 -and ($referenceBytes -eq 0 -or $candidateBytes -eq 0)) {
        throw 'endurance checkpoint response byte totals are invalid'
    }
    if ($consecutiveReferenceFailures -ge [uint64]$MaxConsecutiveReferenceFailures) {
        throw 'endurance checkpoint ended during a reference outage'
    }
    if ($referenceErrors -gt [uint64]$MaximumReferenceErrors -or
        $candidateErrors -gt [uint64]$MaximumCandidateErrors) {
        throw 'endurance checkpoint exceeded its error budget'
    }
    if ($completedBeforeSeconds -ge $DurationSeconds) { throw 'endurance checkpoint already reached the requested duration' }
}

$start = [Diagnostics.ProcessStartInfo]::new()
Reset-OwnedCandidateEnvironment $start
$start.FileName = $serverBinary
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$Port"
$start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "$candidateBase/ows"
$start.Environment['GEOSERVER_RS_ALLOW_ANONYMOUS_READ'] = 'true'
$start.Environment['GEOSERVER_RS_TILE_CACHE_DIR'] = $cacheRoot
$process = [Diagnostics.Process]::new()
$process.StartInfo = $start
if (-not $process.Start()) { throw 'candidate process start failed' }
$standardOutputDrain = $process.StandardOutput.BaseStream.CopyToAsync([IO.Stream]::Null)
$standardErrorDrain = $process.StandardError.BaseStream.CopyToAsync([IO.Stream]::Null)

function Write-EnduranceState([bool]$Completed, [uint64]$ElapsedThisRunSeconds) {
    if ($null -ne $qualificationBinding) {
        Assert-EnduranceQualificationBindingPreserved $qualificationBinding
    }
    [uint64]$workloadPairs = 0
    [uint64]$workloadReferenceErrors = 0
    [uint64]$workloadCandidateErrors = 0
    foreach ($row in $workloadStats.Values) {
        if ([uint64]$row.reference_error_count -gt [uint64]$row.pair_count -or
            [uint64]$row.candidate_error_count -gt [uint64]$row.pair_count) {
            throw 'endurance workload error count exceeds pair count'
        }
        Assert-WorkloadErrorCategories $row
        $workloadPairs += [uint64]$row.pair_count
        $workloadReferenceErrors += [uint64]$row.reference_error_count
        $workloadCandidateErrors += [uint64]$row.candidate_error_count
    }
    if ($workloadPairs -ne $pairCount -or $workloadReferenceErrors -ne $referenceErrors -or
        $workloadCandidateErrors -ne $candidateErrors) {
        throw 'endurance workload aggregates are inconsistent'
    }
    if ([uint64]$referenceLatencies.Count -ne $pairCount -or
        [uint64]$candidateLatencies.Count -ne $pairCount -or
        $referenceLatencies.Count -gt $maximumSamplesPerServer -or
        $candidateLatencies.Count -gt $maximumSamplesPerServer) {
        throw 'endurance sample cardinality is inconsistent'
    }
    if ($pairCount -gt 0 -and ($referenceBytes -eq 0 -or $candidateBytes -eq 0)) {
        throw 'endurance response byte totals are invalid'
    }
    if ($candidateProcessStarts -eq 0) { throw 'endurance candidate process start count is invalid' }
    $process.Refresh()
    [uint64]$rssCurrent = $process.WorkingSet64
    [uint64]$observedPeak = $process.PeakWorkingSet64
    $script:rssPeak = [Math]::Max($script:rssPeak, $observedPeak)
    [uint64]$completedDuration = [Math]::Min([uint64]$DurationSeconds, $completedBeforeSeconds + $ElapsedThisRunSeconds)
    $script:freeMemoryCurrentMiB = Get-FreePhysicalMemoryMiB
    $script:freeMemoryMinimumMiB = [Math]::Min(
        $script:freeMemoryMinimumMiB,
        $script:freeMemoryCurrentMiB)
    $script:memoryRequirementPreserved = $MinimumFreeMemoryMiB -eq 0 -or
        $script:freeMemoryCurrentMiB -ge [uint64]$MinimumFreeMemoryMiB
    $stateCompleted = $Completed -and $script:memoryRequirementPreserved
    $script:checkpointSequence++
    $body = [ordered]@{
        schema_version = 1
        release_evidence = $false
        completed = $stateCompleted
        workload_revision = $workloadRevision
        workload_count = $workloads.Count
        requested_duration_seconds = $DurationSeconds
        completed_duration_seconds = $completedDuration
        pacing_milliseconds = $PacingMilliseconds
        max_consecutive_reference_failures = $MaxConsecutiveReferenceFailures
        maximum_reference_errors = $MaximumReferenceErrors
        maximum_candidate_errors = $MaximumCandidateErrors
        consecutive_reference_failures = $consecutiveReferenceFailures
        checkpoint_sequence = $script:checkpointSequence
        candidate_process_starts = $candidateProcessStarts
        pair_count = $pairCount
        source_binding = if ($null -eq $qualificationBinding) { $null } else { $qualificationBinding.Evidence }
        host_memory = [ordered]@{
            minimum_start_required_mib = $MinimumStartFreeMemoryMiB
            minimum_required_mib = $MinimumFreeMemoryMiB
            free_memory_at_start_mib = $freeMemoryAtStartMiB
            free_memory_current_mib = $script:freeMemoryCurrentMiB
            free_memory_minimum_mib = $script:freeMemoryMinimumMiB
            requirement_preserved = $script:memoryRequirementPreserved
        }
        workloads = @($workloadStats.Values)
        reference = [ordered]@{
            request_count = $referenceLatencies.Count
            error_count = $referenceErrors
            response_bytes = $referenceBytes
            latency_microseconds = $referenceLatencies
        }
        candidate = [ordered]@{
            request_count = $candidateLatencies.Count
            error_count = $candidateErrors
            response_bytes = $candidateBytes
            latency_microseconds = $candidateLatencies
            rss_start_bytes = $rssStart
            rss_current_bytes = $rssCurrent
            rss_peak_bytes = $script:rssPeak
            rss_growth_bytes = [uint64][Math]::Max(0, [int64]$rssCurrent - [int64]$rssStart)
            readiness_preserved = $true
        }
    }
    $temporaryCheckpoint = Join-Path $evidence ("checkpoint-{0}.tmp" -f [Guid]::NewGuid().ToString('N'))
    $body | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $temporaryCheckpoint -Encoding utf8
    Move-Item -LiteralPath $temporaryCheckpoint -Destination $checkpointPath -Force
    if ($stateCompleted) { Copy-Item -LiteralPath $checkpointPath -Destination $summaryPath -Force }
    if (-not $script:memoryRequirementPreserved) {
        throw 'host free memory fell below the endurance minimum'
    }
}

try {
    $startupDeadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    $ready = $false
    while ([DateTime]::UtcNow -lt $startupDeadline) {
        if ($process.HasExited) { throw 'candidate exited during startup' }
        $referenceFailed = $false
        $referenceErrorKind = $null
        try {
            $response = Invoke-WebRequest -Uri "$candidateBase/health/ready" -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$response.StatusCode -eq 200) { $ready = $true; break }
        } catch { }
        Start-Sleep -Milliseconds 100
    }
    if (-not $ready) { throw 'candidate readiness timeout' }
    $process.Refresh()
    if ($rssStart -eq 0) { $rssStart = [uint64]$process.WorkingSet64 }
    $rssPeak = [Math]::Max($rssPeak, [uint64]$process.PeakWorkingSet64)
    if ($rssStart -eq 0) { throw 'candidate RSS baseline is unavailable' }

    try {
        $preflightWorkload = $workloads[0]
        $preflightReference = [UriBuilder]::new([Uri](Get-Setting 'REFERENCE_URL'))
        $preflightReference.Path = $preflightReference.Path.TrimEnd('/') + $preflightWorkload.path
        $preflightReference.Query = $preflightWorkload.query
        $referenceHealth = Invoke-WebRequest -Uri $preflightReference.Uri.AbsoluteUri -TimeoutSec 5 -SkipHttpErrorCheck
        if ([int]$referenceHealth.StatusCode -ne 200 -or
            (Get-BaseMediaType $referenceHealth) -ne $preflightWorkload.media) {
            throw 'reference preflight response is invalid'
        }
    } catch {
        throw 'reference server is unavailable before endurance run'
    }

    $runWatch = [Diagnostics.Stopwatch]::StartNew()
    $nextCheckpoint = [uint64]$CheckpointSeconds
    [int]$workloadIndex = [int]($pairCount % [uint64]$workloads.Count)
    while ($completedBeforeSeconds + [uint64]$runWatch.Elapsed.TotalSeconds -lt [uint64]$DurationSeconds) {
        if ($process.HasExited) { throw 'candidate exited during endurance run' }
        $workload = $workloads[$workloadIndex]
        $workloadIndex = ($workloadIndex + 1) % $workloads.Count
        $reference = [UriBuilder]::new([Uri](Get-Setting 'REFERENCE_URL'))
        $reference.Path = $reference.Path.TrimEnd('/') + $workload.path
        $reference.Query = $workload.query
        $candidate = [UriBuilder]::new([Uri]$candidateBase)
        $candidate.Path = $workload.path
        $candidate.Query = $workload.query

        $referenceFailed = $false
        $referenceErrorKind = $null
        $referenceErrorStatus = $null
        $referenceErrorMedia = $null
        $referenceErrorDigest = $null
        $watch = [Diagnostics.Stopwatch]::StartNew()
        try {
            if ($InjectedReferenceTransportFailureAtPair -gt 0 -and
                $pairCount + 1 -eq [uint64]$InjectedReferenceTransportFailureAtPair) {
                throw 'injected reference transport failure'
            }
            $response = Invoke-WebRequest -Uri $reference.Uri.AbsoluteUri -TimeoutSec 30 -SkipHttpErrorCheck
            $watch.Stop()
            $referenceBytes += Get-ResponseByteCount $response.Content
            $observedMedia = Get-BaseMediaType $response
            if ([int]$response.StatusCode -ne 200) {
                $referenceErrors++; $referenceFailed = $true; $referenceErrorKind = 'status'
                $referenceErrorStatus = [int]$response.StatusCode
                $referenceErrorMedia = $observedMedia
                $referenceErrorDigest = Get-ResponseDigest $response.Content
            } elseif ($observedMedia -ne $workload.media) {
                $referenceErrors++; $referenceFailed = $true; $referenceErrorKind = 'media'
                $referenceErrorStatus = [int]$response.StatusCode
                $referenceErrorMedia = $observedMedia
                $referenceErrorDigest = Get-ResponseDigest $response.Content
            }
        } catch {
            $watch.Stop(); $referenceErrors++; $referenceFailed = $true; $referenceErrorKind = 'transport'
        }
        $referenceLatencies.Add([uint64][Math]::Ceiling([double]$watch.ElapsedTicks * 1000000.0 / [Diagnostics.Stopwatch]::Frequency))
        if ($referenceFailed) {
            $consecutiveReferenceFailures++
        } else {
            $consecutiveReferenceFailures = 0
        }

        $watch.Restart()
        $candidateFailed = $false
        $candidateErrorKind = $null
        $candidateErrorStatus = $null
        $candidateErrorMedia = $null
        $candidateErrorDigest = $null
        try {
            $response = Invoke-WebRequest -Uri $candidate.Uri.AbsoluteUri -TimeoutSec 30 -SkipHttpErrorCheck
            $watch.Stop()
            $candidateBytes += Get-ResponseByteCount $response.Content
            $observedMedia = Get-BaseMediaType $response
            if ([int]$response.StatusCode -ne 200) {
                $candidateErrors++; $candidateFailed = $true; $candidateErrorKind = 'status'
                $candidateErrorStatus = [int]$response.StatusCode
                $candidateErrorMedia = $observedMedia
                $candidateErrorDigest = Get-ResponseDigest $response.Content
            } elseif ($observedMedia -ne $workload.media) {
                $candidateErrors++; $candidateFailed = $true; $candidateErrorKind = 'media'
                $candidateErrorStatus = [int]$response.StatusCode
                $candidateErrorMedia = $observedMedia
                $candidateErrorDigest = Get-ResponseDigest $response.Content
            }
        } catch {
            $watch.Stop(); $candidateErrors++; $candidateFailed = $true; $candidateErrorKind = 'transport'
        }
        $candidateLatencies.Add([uint64][Math]::Ceiling([double]$watch.ElapsedTicks * 1000000.0 / [Diagnostics.Stopwatch]::Frequency))
        $pairCount++
        $workloadStats[$workload.name].pair_count++
        if ($referenceFailed) { $workloadStats[$workload.name].reference_error_count++ }
        if ($candidateFailed) { $workloadStats[$workload.name].candidate_error_count++ }
        switch ($referenceErrorKind) {
            'status' { $workloadStats[$workload.name].reference_status_error_count++ }
            'media' { $workloadStats[$workload.name].reference_media_error_count++ }
            'transport' { $workloadStats[$workload.name].reference_transport_error_count++ }
        }
        switch ($candidateErrorKind) {
            'status' { $workloadStats[$workload.name].candidate_status_error_count++ }
            'media' { $workloadStats[$workload.name].candidate_media_error_count++ }
            'transport' { $workloadStats[$workload.name].candidate_transport_error_count++ }
        }
        if ($referenceFailed) {
            $workloadStats[$workload.name].reference_last_error_kind = $referenceErrorKind
            $workloadStats[$workload.name].reference_last_error_status_code = $referenceErrorStatus
            $workloadStats[$workload.name].reference_last_error_media_type = $referenceErrorMedia
            $workloadStats[$workload.name].reference_last_error_body_sha256 = $referenceErrorDigest
        }
        if ($candidateFailed) {
            $workloadStats[$workload.name].candidate_last_error_kind = $candidateErrorKind
            $workloadStats[$workload.name].candidate_last_error_status_code = $candidateErrorStatus
            $workloadStats[$workload.name].candidate_last_error_media_type = $candidateErrorMedia
            $workloadStats[$workload.name].candidate_last_error_body_sha256 = $candidateErrorDigest
        }
        if ($referenceLatencies.Count -gt $maximumSamplesPerServer -or $candidateLatencies.Count -gt $maximumSamplesPerServer) {
            throw 'endurance sample limit exceeded'
        }

        if ($consecutiveReferenceFailures -ge [uint64]$MaxConsecutiveReferenceFailures) {
            Write-EnduranceState $false ([uint64]$runWatch.Elapsed.TotalSeconds)
            throw 'reference server consecutive failure limit reached'
        }
        if ($referenceErrors -gt [uint64]$MaximumReferenceErrors -or
            $candidateErrors -gt [uint64]$MaximumCandidateErrors) {
            Write-EnduranceState $false ([uint64]$runWatch.Elapsed.TotalSeconds)
            throw 'endurance zero-error budget exceeded'
        }

        [uint64]$elapsed = [uint64]$runWatch.Elapsed.TotalSeconds
        if ($elapsed -ge $nextCheckpoint) {
            $health = Invoke-WebRequest -Uri "$candidateBase/health/ready" -TimeoutSec 5 -SkipHttpErrorCheck
            if ([int]$health.StatusCode -ne 200) { throw 'candidate readiness was lost during endurance run' }
            Write-EnduranceState $false $elapsed
            $nextCheckpoint = $elapsed + [uint64]$CheckpointSeconds
            if ($PauseAfterSeconds -gt 0 -and $elapsed -ge [uint64]$PauseAfterSeconds) {
                Write-Output 'ENDURANCE_CHECKPOINT_PAUSED=TRUE'
                Write-Output "ENDURANCE_CHECKPOINT_SECONDS=$($completedBeforeSeconds + $elapsed)"
                return
            }
        }
        Start-Sleep -Milliseconds $PacingMilliseconds
    }

    $runWatch.Stop()
    Write-EnduranceState $true ([uint64]$runWatch.Elapsed.TotalSeconds)
    if ($referenceErrors -ne 0 -or $candidateErrors -ne 0 -or $pairCount -eq 0) {
        throw 'endurance run observed errors or no request pairs'
    }
    Write-Output 'ENDURANCE_SMOKE_GATE=PASS'
    Write-Output "ENDURANCE_COMPLETED_SECONDS=$DurationSeconds"
    Write-Output "ENDURANCE_REQUEST_PAIRS=$pairCount"
} finally {
    if (-not $process.HasExited) { $process.Kill($true) }
    if (-not $process.WaitForExit(10000)) { throw 'candidate process cleanup timeout' }
    $process.Refresh()
    if (-not $process.HasExited) { throw 'candidate process cleanup was not observed' }
    if (-not $standardOutputDrain.Wait(10000) -or -not $standardErrorDrain.Wait(10000)) {
        throw 'candidate output drain cleanup timeout'
    }
    if (@(Get-NetTCPConnection -State Listen -LocalPort $Port -ErrorAction SilentlyContinue).Count -ne 0) {
        throw 'candidate listener remained after endurance cleanup'
    }
    if (Test-Path -LiteralPath $cacheRoot -PathType Container) {
        $resolvedCacheRoot = (Resolve-Path -LiteralPath $cacheRoot).Path
        if (-not $resolvedCacheRoot.StartsWith("$temporaryBase$separator", [StringComparison]::OrdinalIgnoreCase)) {
            throw 'refusing to clean cache outside the isolated temporary boundary'
        }
        Remove-Item -LiteralPath $resolvedCacheRoot -Recurse -Force
    }
}
