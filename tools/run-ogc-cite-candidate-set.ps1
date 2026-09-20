param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedQualificationCommit,
    [string]$CandidateBinary,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedCandidateBinaryDigest,
    [string]$SourcePreparationDirectory,
    [string]$OutputDirectory,
    [string]$EnvFile,
    [string]$CandidateDataDirectory,
    [string]$CandidateWfs20DataDirectory,
    [string]$CandidateAttemptDirectory,
    [string]$CandidateHistoryPath,
    [string]$CandidateTileCacheDirectory,
    [string]$CandidateStatePath,
    [string]$CandidateWfs20HistoryPath,
    [string]$CandidateWfs20TileCacheDirectory,
    [string]$CandidateWfs20StatePath,
    [string]$ReusablePrefixDirectory,
    [ValidateRange(0, 6)] [int]$ExpectedReusableSuiteCount = 0,
    [ValidatePattern('^[A-Za-z_][A-Za-z0-9_]{0,62}$')]
    [string]$CandidateLockSchema = 'tastegeo_wfs_lock',
    [ValidatePattern('^[A-Za-z_][A-Za-z0-9_]{0,62}$')]
    [string]$CandidateLockPrefix = 'wfs',
    [switch]$FullApplicability,
    [switch]$PrebuiltCandidate,
    [ValidateRange(5, 120)] [int]$StartupTimeoutSeconds = 30,
    [switch]$ValidateOnly,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$rust = Split-Path -Parent $PSScriptRoot
$project = Split-Path -Parent $rust
$consoleRunner = Join-Path $PSScriptRoot 'run-ogc-cite-console.ps1'
$executionPolicyPath = Join-Path $rust 'docs\ogc-cite-console-execution-policy.json'
$suitePolicyPath = Join-Path $rust 'docs\ogc-cite-suite-policy.json'
$cardinalityPolicyPath = Join-Path $rust 'docs\ogc-cite-exact-v013-cardinality-policy.json'
$requiredSuites = @(
    'ets-wms11', 'ets-wms13', 'ets-wfs10', 'ets-wfs11',
    'ets-wfs20', 'ets-wmts10', 'ets-wcs10'
)
$cardinalityPolicy = Get-Content -LiteralPath $cardinalityPolicyPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16
$expectedSuiteResults = @{
    'ets-wms11' = [pscustomobject]@{
        total = [int]$cardinalityPolicy.wms11.expected_total
        passed = [int]$cardinalityPolicy.wms11.expected_passed
        skipped = [int]$cardinalityPolicy.wms11.expected_skipped
    }
    'ets-wms13' = [pscustomobject]@{
        total = [int]$cardinalityPolicy.wms13.expected_total
        passed = [int]$cardinalityPolicy.wms13.expected_passed
        skipped = [int]$cardinalityPolicy.wms13.expected_skipped
    }
    'ets-wfs10' = [pscustomobject]@{ total = 290; passed = 290; skipped = 0 }
    'ets-wfs11' = [pscustomobject]@{ total = 99; passed = 99; skipped = 0 }
    'ets-wfs20' = [pscustomobject]@{ total = 183; passed = 183; skipped = 0 }
    'ets-wmts10' = [pscustomobject]@{ total = 62; passed = 62; skipped = 0 }
    'ets-wcs10' = [pscustomobject]@{ total = 80; passed = 80; skipped = 0 }
}

function Get-RegularSnapshot {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [long]$MaximumBytes,
        [Parameter(Mandatory)] [string]$Label
    )

    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or
        $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw "$Label is not a bounded regular file"
    }
    [pscustomobject]@{
        Path = $item.FullName
        Bytes = [long]$item.Length
        Digest = 'sha256:' + (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-SnapshotUnchanged {
    param($Snapshot, [long]$MaximumBytes, [string]$Label)
    $current = Get-RegularSnapshot -Path $Snapshot.Path -MaximumBytes $MaximumBytes -Label $Label
    if ($current.Bytes -ne $Snapshot.Bytes -or $current.Digest -cne $Snapshot.Digest) {
        throw "$Label changed during the OGC CITE candidate set"
    }
}

function Assert-UniqueJsonProperties {
    param([Parameter(Mandatory)] [System.Text.Json.JsonElement]$Element, [int]$Depth = 0)
    if ($Depth -gt 32) { throw 'OGC CITE candidate-set JSON exceeds the nesting limit' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) {
                throw 'OGC CITE candidate-set JSON contains a duplicate key'
            }
            Assert-UniqueJsonProperties -Element $property.Value -Depth ($Depth + 1)
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        foreach ($child in $Element.EnumerateArray()) {
            Assert-UniqueJsonProperties -Element $child -Depth ($Depth + 1)
        }
    }
}

function Read-StrictJson {
    param([string]$Path, [long]$MaximumBytes, [string]$Label)
    $snapshot = Get-RegularSnapshot -Path $Path -MaximumBytes $MaximumBytes -Label $Label
    $bytes = [IO.File]::ReadAllBytes($snapshot.Path)
    try {
        $options = [System.Text.Json.JsonDocumentOptions]::new()
        $options.AllowTrailingCommas = $false
        $options.CommentHandling = [System.Text.Json.JsonCommentHandling]::Disallow
        $stream = [IO.MemoryStream]::new($bytes, $false)
        try {
            $document = [System.Text.Json.JsonDocument]::Parse($stream, $options)
            try { Assert-UniqueJsonProperties -Element $document.RootElement } finally { $document.Dispose() }
        } finally { $stream.Dispose() }
        $value = [Text.Encoding]::UTF8.GetString($bytes) | ConvertFrom-Json -Depth 32
    } catch {
        throw "$Label is not strict JSON"
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
    [pscustomobject]@{ Snapshot = $snapshot; Value = $value }
}

function Write-CreateNewUtf8 {
    param([string]$Path, [string]$Body)
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes($Body)
    try {
        $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
        try {
            $stream.Write($bytes, 0, $bytes.Length)
            $stream.Flush($true)
        } finally { $stream.Dispose() }
    } finally { [Array]::Clear($bytes, 0, $bytes.Length) }
}

function Assert-SuiteSequence {
    param([object[]]$Actual, [string]$Label)
    $names = @($Actual | ForEach-Object { [string]$_ })
    if ($names.Count -ne $requiredSuites.Count -or
        @(Compare-Object $names $requiredSuites -SyncWindow 0).Count -ne 0) {
        throw "$Label does not contain the exact ordered suite set"
    }
}

function Assert-TrackedSourceState {
    param([string]$ExpectedCommit)
    $head = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedCommit) {
        throw 'OGC CITE source revision differs from the expected commit'
    }
    & git -C $rust diff --quiet --exit-code HEAD --
    if ($LASTEXITCODE -ne 0) { throw 'OGC CITE source has tracked worktree changes' }
    & git -C $rust diff --cached --quiet --exit-code HEAD --
    if ($LASTEXITCODE -ne 0) { throw 'OGC CITE source has staged changes' }
}

function Assert-ExecutionManifest {
    param([string]$SuiteDirectory, [string]$SuiteId, $ExecutionContract, $SuitePin,
        $ExpectedResult, [string]$ExpectedCandidateBinarySha256,
        [string]$ExpectedAuthenticationIdentity = 'anonymous-read-only')

    $suiteItem = Get-Item -LiteralPath $SuiteDirectory -Force -ErrorAction Stop
    if (-not $suiteItem.PSIsContainer -or $suiteItem.LinkType -or
        ($suiteItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw "OGC CITE $SuiteId output is not a regular directory"
    }
    $expectedFiles = @('ctl-summary.xml', 'earl-results.rdf', 'execution-manifest.json', 'runner.log.sanitized.txt')
    $actualFiles = @(Get-ChildItem -LiteralPath $SuiteDirectory -Force -File |
        ForEach-Object { $_.Name } | Sort-Object)
    if (@(Get-ChildItem -LiteralPath $SuiteDirectory -Force -Directory).Count -ne 0 -or
        @(Compare-Object $actualFiles ($expectedFiles | Sort-Object) -SyncWindow 0).Count -ne 0) {
        throw "OGC CITE $SuiteId output inventory is invalid"
    }

    $manifestRecord = Read-StrictJson -Path (Join-Path $SuiteDirectory 'execution-manifest.json') `
        -MaximumBytes 1MB -Label "OGC CITE $SuiteId execution manifest"
    $manifest = $manifestRecord.Value
    if ($null -eq $ExpectedResult -or
        [long]$manifest.total -ne [long]$ExpectedResult.total -or
        [long]$manifest.passed -ne [long]$ExpectedResult.passed -or
        [long]$manifest.skipped -ne [long]$ExpectedResult.skipped) {
        throw "OGC CITE $SuiteId execution cardinality differs from the fixed combined profile"
    }
    $zeroFields = @('failed', 'inherited_failure', 'not_tested', 'warning', 'best_practice', 'earl_failed')
    foreach ($field in $zeroFields) {
        if ([long]$manifest.$field -ne 0) { throw "OGC CITE $SuiteId has a nonzero $field count" }
    }
    $ctlOnly = [long]$manifest.total - [long]$manifest.earl_total
    $ctlAccounted = [long]$manifest.passed + [long]$manifest.failed +
        [long]$manifest.inherited_failure + [long]$manifest.not_tested +
        [long]$manifest.skipped + [long]$manifest.warning + [long]$manifest.best_practice
    $earlAccounted = [long]$manifest.earl_passed + [long]$manifest.earl_failed +
        [long]$manifest.earl_skipped
    $archiveDigestFields = @(
        'console_bin_sha256', 'console_base_sha256', 'teamengine_common_libs_sha256',
        'ctl_zip_sha256', 'deps_zip_sha256'
    )
    $archiveDigestInvalid = @($archiveDigestFields | Where-Object {
            [string]$manifest.$_ -notmatch '^[0-9a-f]{64}$'
        }).Count -ne 0
    if ([int]$manifest.schema_version -ne 1 -or
        [string]$manifest.suite_id -cne $SuiteId -or
        [string]$manifest.report_id -cne [string]$ExecutionContract.report_id -or
        [string]$manifest.suite_version -cne [string]$SuitePin.suite_version -or
        [string]$manifest.suite_commit -cne [string]$SuitePin.suite_commit -or
        [string]$manifest.target -cne 'candidate' -or
        [string]$manifest.candidate_execution_mode -cne 'prebuilt-release' -or
        [string]$manifest.candidate_binary_sha256 -cne $ExpectedCandidateBinarySha256 -or
        $archiveDigestInvalid -or
        [string]$manifest.authentication_identity -cne $ExpectedAuthenticationIdentity -or
        [bool]$manifest.target_url_materialized -or [bool]$manifest.release_eligible -or
        -not [bool]$manifest.official_suite_passed -or [int]$manifest.exit_code -ne 0 -or
        [string]$manifest.verdict -cne 'pass' -or [long]$manifest.passed -le 0 -or
        [long]$manifest.total -ne $ctlAccounted -or
        [long]$manifest.earl_total -ne $earlAccounted -or
        $ctlOnly -lt 0 -or
        ([long]$manifest.earl_passed + $ctlOnly) -ne [long]$manifest.passed -or
        [long]$manifest.earl_skipped -ne [long]$manifest.skipped) {
        throw "OGC CITE $SuiteId execution manifest is not an applicable zero-error PASS"
    }

    $report = Get-RegularSnapshot -Path (Join-Path $SuiteDirectory 'earl-results.rdf') `
        -MaximumBytes 64MB -Label "OGC CITE $SuiteId EARL report"
    $summary = Get-RegularSnapshot -Path (Join-Path $SuiteDirectory 'ctl-summary.xml') `
        -MaximumBytes 1MB -Label "OGC CITE $SuiteId CTL summary"
    $sanitizedLog = Get-RegularSnapshot -Path (Join-Path $SuiteDirectory 'runner.log.sanitized.txt') `
        -MaximumBytes 64MB -Label "OGC CITE $SuiteId sanitized log"
    if ($report.Bytes -ne [long]$manifest.report_bytes -or
        $report.Digest -cne ('sha256:' + [string]$manifest.report_sha256) -or
        $summary.Bytes -ne [long]$manifest.summary_bytes -or
        $summary.Digest -cne ('sha256:' + [string]$manifest.summary_sha256)) {
        throw "OGC CITE $SuiteId published report binding is invalid"
    }

    [pscustomobject]@{
        suite_id = $SuiteId
        report_id = [string]$manifest.report_id
        suite_version = [string]$manifest.suite_version
        candidate_binary_sha256 = [string]$manifest.candidate_binary_sha256
        console_bin_sha256 = [string]$manifest.console_bin_sha256
        console_base_sha256 = [string]$manifest.console_base_sha256
        teamengine_common_libs_sha256 = [string]$manifest.teamengine_common_libs_sha256
        ctl_zip_sha256 = [string]$manifest.ctl_zip_sha256
        deps_zip_sha256 = [string]$manifest.deps_zip_sha256
        execution_manifest_path = "$SuiteId/execution-manifest.json"
        execution_manifest_bytes = $manifestRecord.Snapshot.Bytes
        execution_manifest_sha256 = $manifestRecord.Snapshot.Digest
        report_path = "$SuiteId/earl-results.rdf"
        report_bytes = $report.Bytes
        report_sha256 = $report.Digest
        summary_path = "$SuiteId/ctl-summary.xml"
        summary_bytes = $summary.Bytes
        summary_sha256 = $summary.Digest
        sanitized_log_path = "$SuiteId/runner.log.sanitized.txt"
        sanitized_log_bytes = $sanitizedLog.Bytes
        sanitized_log_sha256 = $sanitizedLog.Digest
        total = [long]$manifest.total
        passed = [long]$manifest.passed
        skipped = [long]$manifest.skipped
        verdict = 'pass'
    }
}

function Import-ReusablePrefix {
    param(
        [Parameter(Mandatory)] [string]$SourceDirectory,
        [Parameter(Mandatory)] [string]$StagingDirectory,
        [Parameter(Mandatory)] $CandidateSnapshot,
        [Parameter(Mandatory)] [string]$ExpectedSourceCommit,
        [Parameter(Mandatory)] $ExecutionPolicy,
        [Parameter(Mandatory)] $SuitePolicy
    )

    if (-not [IO.Path]::IsPathFullyQualified($SourceDirectory)) {
        throw 'reusable OGC CITE prefix must be an absolute path'
    }
    $source = [IO.Path]::GetFullPath($SourceDirectory)
    $sourceItem = Get-Item -LiteralPath $source -Force -ErrorAction Stop
    if (-not $sourceItem.PSIsContainer -or $sourceItem.LinkType -or
        ($sourceItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'reusable OGC CITE prefix is not a regular directory'
    }

    $checkpointRecord = Read-StrictJson -Path (Join-Path $source 'candidate-set-failure.json') `
        -MaximumBytes 1MB -Label 'reusable OGC CITE failure checkpoint'
    $checkpoint = $checkpointRecord.Value
    $completedIds = @($checkpoint.completed_suite_ids | ForEach-Object { [string]$_ })
    if ([int]$checkpoint.schema_version -ne 1 -or [string]$checkpoint.status -cne 'failed' -or
        [bool]$checkpoint.release_eligible -or [bool]$checkpoint.resumable -or
        [string]$checkpoint.source_commit -cne $ExpectedSourceCommit -or
        [string]$checkpoint.candidate_binary_sha256 -cne $CandidateSnapshot.Digest -or
        [int]$checkpoint.required_suite_count -ne $requiredSuites.Count -or
        [int]$checkpoint.completed_suite_count -ne $completedIds.Count -or
        $completedIds.Count -le 0 -or $completedIds.Count -ge $requiredSuites.Count -or
        [string]$checkpoint.failed_suite_id -cne $requiredSuites[$completedIds.Count]) {
        throw 'reusable OGC CITE failure checkpoint binding is invalid'
    }
    for ($index = 0; $index -lt $completedIds.Count; $index++) {
        if ($completedIds[$index] -cne $requiredSuites[$index]) {
            throw 'reusable OGC CITE suites are not an exact completed prefix'
        }
    }

    $records = [Collections.Generic.List[object]]::new()
    foreach ($suiteId in $completedIds) {
        $executionContract = @($ExecutionPolicy.suites | Where-Object suite_id -CEQ $suiteId)
        $suitePin = @($SuitePolicy.reports | Where-Object suite_id -CEQ $suiteId)
        if ($executionContract.Count -ne 1 -or $suitePin.Count -ne 1) {
            throw 'reusable OGC CITE suite policy cardinality is invalid'
        }
        $sourceSuite = Join-Path $source $suiteId
        $record = Assert-ExecutionManifest -SuiteDirectory $sourceSuite -SuiteId $suiteId `
            -ExecutionContract $executionContract[0] -SuitePin $suitePin[0] `
            -ExpectedResult $expectedSuiteResults[$suiteId] `
            -ExpectedCandidateBinarySha256 $CandidateSnapshot.Digest.Substring(7) `
            -ExpectedAuthenticationIdentity $(if ($suiteId -in @('ets-wfs20', 'ets-wmts10')) {
                    'isolated-operation-scoped-forwarder'
                } else { 'anonymous-read-only' })
        $destinationSuite = Join-Path $StagingDirectory $suiteId
        Copy-Item -LiteralPath $sourceSuite -Destination $destinationSuite -Recurse
        $copiedRecord = Assert-ExecutionManifest -SuiteDirectory $destinationSuite -SuiteId $suiteId `
            -ExecutionContract $executionContract[0] -SuitePin $suitePin[0] `
            -ExpectedResult $expectedSuiteResults[$suiteId] `
            -ExpectedCandidateBinarySha256 $CandidateSnapshot.Digest.Substring(7) `
            -ExpectedAuthenticationIdentity $(if ($suiteId -in @('ets-wfs20', 'ets-wmts10')) {
                    'isolated-operation-scoped-forwarder'
                } else { 'anonymous-read-only' })
        if ($record.execution_manifest_sha256 -cne $copiedRecord.execution_manifest_sha256 -or
            $record.report_sha256 -cne $copiedRecord.report_sha256 -or
            $record.summary_sha256 -cne $copiedRecord.summary_sha256 -or
            $record.sanitized_log_sha256 -cne $copiedRecord.sanitized_log_sha256) {
            throw "reusable OGC CITE $suiteId changed while being imported"
        }
        $records.Add($copiedRecord)
    }

    [pscustomobject]@{
        CompletedSuiteIds = $completedIds
        Reports = @($records)
        CheckpointBytes = $checkpointRecord.Snapshot.Bytes
        CheckpointDigest = $checkpointRecord.Snapshot.Digest
        QualificationCommit = [string]$checkpoint.qualification_commit
        FailedSuiteId = [string]$checkpoint.failed_suite_id
    }
}

function Invoke-ConsoleSuite {
    param([string]$SuiteId, [string]$SuiteOutput)
    $suiteDataDirectory = if ($SuiteId -ceq 'ets-wfs20') {
        $CandidateWfs20DataDirectory
    } else {
        $CandidateDataDirectory
    }
    $suiteHistoryPath = if ($SuiteId -ceq 'ets-wfs20') {
        $CandidateWfs20HistoryPath
    } else { $CandidateHistoryPath }
    $suiteTileCacheDirectory = if ($SuiteId -ceq 'ets-wfs20') {
        $CandidateWfs20TileCacheDirectory
    } else { $CandidateTileCacheDirectory }
    $suiteStatePath = if ($SuiteId -ceq 'ets-wfs20') {
        $CandidateWfs20StatePath
    } else { $CandidateStatePath }
    $runtimeRoot = [IO.Path]::GetFullPath((Join-Path $rust '.runtime'))
    $consoleOutput = Join-Path $runtimeRoot `
        ('ogc-cite-candidate-suite-' + [guid]::NewGuid().ToString('N'))
    $hostExecutable = (Get-Process -Id $PID).Path
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $hostExecutable
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WindowStyle = [Diagnostics.ProcessWindowStyle]::Hidden
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($argument in @(
            '-NoProfile', '-File', $consoleRunner,
            '-SuiteId', $SuiteId,
            '-Target', 'candidate',
            '-CandidateBinary', $CandidateBinary,
            '-SourcePreparationDirectory', $SourcePreparationDirectory,
            '-OutputDirectory', $consoleOutput,
            '-StartupTimeoutSeconds', [string]$StartupTimeoutSeconds
        )) { [void]$start.ArgumentList.Add($argument) }
    if ($PrebuiltCandidate) {
        [void]$start.ArgumentList.Add('-PrebuiltCandidate')
    }
    if (-not [string]::IsNullOrWhiteSpace($EnvFile)) {
        [void]$start.ArgumentList.Add('-EnvFile')
        [void]$start.ArgumentList.Add($EnvFile)
    }
    if (-not [string]::IsNullOrWhiteSpace($suiteDataDirectory)) {
        [void]$start.ArgumentList.Add('-CandidateDataDirectory')
        [void]$start.ArgumentList.Add($suiteDataDirectory)
    }
    if ($FullApplicability -and $SuiteId -in @('ets-wfs20', 'ets-wmts10')) {
        foreach ($argument in @(
                '-AuthenticatedForwarding',
                '-CandidateAttemptDirectory', $CandidateAttemptDirectory,
                '-CandidateHistoryPath', $suiteHistoryPath,
                '-CandidateTileCacheDirectory', $suiteTileCacheDirectory,
                '-CandidateStatePath', $suiteStatePath,
                '-CandidateLockSchema', $CandidateLockSchema,
                '-CandidateLockPrefix', $CandidateLockPrefix
            )) { [void]$start.ArgumentList.Add($argument) }
        if ($SuiteId -ceq 'ets-wfs20') {
            [void]$start.ArgumentList.Add('-Wfs202ExecutionProfile')
        }
    }
    $process = [Diagnostics.Process]::new()
    $process.StartInfo = $start
    try {
        if (-not $process.Start()) { throw 'OGC CITE console child did not start' }
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $maximumWaitMilliseconds =
            ([int]$executionPolicy.timeout_seconds + $StartupTimeoutSeconds + 180) * 1000
        $exitCode = 0
        if (-not $process.WaitForExit($maximumWaitMilliseconds)) {
            $process.Kill($true)
            $process.WaitForExit()
            $stdout.GetAwaiter().GetResult() | Out-Null
            $stderr.GetAwaiter().GetResult() | Out-Null
            $exitCode = 124
        } else {
            $stdout.GetAwaiter().GetResult() | Out-Null
            $stderr.GetAwaiter().GetResult() | Out-Null
            $exitCode = [int]$process.ExitCode
        }
        if ([IO.Directory]::Exists($consoleOutput)) {
            if ([IO.File]::Exists($SuiteOutput) -or [IO.Directory]::Exists($SuiteOutput)) {
                throw 'OGC CITE suite staging output already exists'
            }
            [IO.Directory]::Move($consoleOutput, $SuiteOutput)
        }
        return $exitCode
    } finally { $process.Dispose() }
}

function Publish-FailureCheckpoint {
    param(
        [string]$StagingDirectory,
        [string]$FinalDirectory,
        [string]$FailedSuiteId,
        [string[]]$CompletedSuites,
        $CandidateSnapshot,
        [string]$SourceCommit,
        [string]$QualificationCommit,
        [string]$Reason
    )
    $allowedReasons = @(
        'runner-failed', 'candidate-mutated', 'source-mutated',
        'invalid-suite-output', 'finalization-failed'
    )
    $finalizationFailure = $FailedSuiteId -ceq 'candidate-set-finalization'
    if ($allowedReasons -cnotcontains $Reason -or
        (($requiredSuites -cnotcontains $FailedSuiteId) -and -not $finalizationFailure) -or
        ($finalizationFailure -and $CompletedSuites.Count -ne $requiredSuites.Count) -or
        (-not $finalizationFailure -and $CompletedSuites.Count -ge $requiredSuites.Count)) {
        throw 'OGC CITE candidate-set failure checkpoint input is invalid'
    }
    $completed = @($CompletedSuites)
    $prefixMatches = $true
    for ($index = 0; $index -lt $completed.Count; $index++) {
        if ($completed[$index] -cne $requiredSuites[$index]) {
            $prefixMatches = $false
            break
        }
    }
    if (-not $prefixMatches -or
        (-not $finalizationFailure -and $requiredSuites[$CompletedSuites.Count] -cne $FailedSuiteId)) {
        throw 'OGC CITE candidate-set completed-suite prefix is invalid'
    }
    $checkpoint = [ordered]@{
        schema_version = 1
        status = 'failed'
        release_eligible = $false
        source_commit = $SourceCommit
        qualification_commit = $QualificationCommit
        candidate_binary_bytes = $CandidateSnapshot.Bytes
        candidate_binary_sha256 = $CandidateSnapshot.Digest
        required_suite_count = $requiredSuites.Count
        completed_suite_count = $CompletedSuites.Count
        completed_suite_ids = @($CompletedSuites)
        failed_suite_id = $FailedSuiteId
        reason = $Reason
        resumable = $false
    }
    Write-CreateNewUtf8 -Path (Join-Path $StagingDirectory 'candidate-set-failure.json') `
        -Body ((($checkpoint | ConvertTo-Json -Depth 8) -replace "`r", '') + "`n")
    [IO.Directory]::Move($StagingDirectory, $FinalDirectory)
}

function Invoke-SelfTest {
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) ('tastegeo-ogc-set-' + [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporaryRoot) | Out-Null
    try {
        Assert-SuiteSequence -Actual $requiredSuites -Label 'self-test suite sequence'
        $cardinalityRejected = $false
        try { Assert-SuiteSequence -Actual $requiredSuites[0..5] -Label 'truncated self-test suite sequence' } catch {
            $cardinalityRejected = $true
        }
        if (-not $cardinalityRejected) { throw 'candidate-set self-test accepted a truncated suite set' }
        Write-Output 'OGC_CITE_CANDIDATE_SET_CARDINALITY_SELF_TEST=PASS'

        $candidatePath = Join-Path $temporaryRoot 'candidate.bin'
        [IO.File]::WriteAllBytes($candidatePath, [byte[]](1, 2, 3, 4))
        $candidate = Get-RegularSnapshot -Path $candidatePath -MaximumBytes 1MB -Label 'self-test candidate'
        [IO.File]::WriteAllBytes($candidatePath, [byte[]](4, 3, 2, 1))
        $mutationRejected = $false
        try { Assert-SnapshotUnchanged -Snapshot $candidate -MaximumBytes 1MB -Label 'self-test candidate' } catch {
            $mutationRejected = $true
        }
        if (-not $mutationRejected) { throw 'candidate-set self-test accepted same-length candidate mutation' }
        Write-Output 'OGC_CITE_CANDIDATE_SET_MUTATION_SELF_TEST=PASS'

        $suiteDirectory = Join-Path $temporaryRoot 'suite-output'
        [IO.Directory]::CreateDirectory($suiteDirectory) | Out-Null
        Write-CreateNewUtf8 -Path (Join-Path $suiteDirectory 'earl-results.rdf') -Body "<rdf/>`n"
        Write-CreateNewUtf8 -Path (Join-Path $suiteDirectory 'ctl-summary.xml') `
            -Body "<ctl-summary/>`n"
        Write-CreateNewUtf8 -Path (Join-Path $suiteDirectory 'runner.log.sanitized.txt') `
            -Body "sanitized`n"
        $selfReport = Get-RegularSnapshot -Path (Join-Path $suiteDirectory 'earl-results.rdf') `
            -MaximumBytes 1MB -Label 'self-test EARL report'
        $selfSummary = Get-RegularSnapshot -Path (Join-Path $suiteDirectory 'ctl-summary.xml') `
            -MaximumBytes 1MB -Label 'self-test CTL summary'
        $selfManifest = [ordered]@{
            schema_version = 1; suite_id = $requiredSuites[0]; report_id = 'CITE-SELF'
            suite_version = '1.0'; suite_commit = ('b' * 40); target = 'candidate'
            candidate_execution_mode = 'prebuilt-release'
            authentication_identity = 'anonymous-read-only'; target_url_materialized = $false
            exit_code = 0; official_suite_passed = $true; total = 3; passed = 2
            failed = 0; inherited_failure = 0; not_tested = 0; skipped = 1
            warning = 0; best_practice = 0; earl_total = 2; earl_passed = 1
            earl_failed = 0; earl_skipped = 1; verdict = 'pass'; release_eligible = $false
            report_sha256 = $selfReport.Digest.Substring(7); report_bytes = $selfReport.Bytes
            summary_sha256 = $selfSummary.Digest.Substring(7); summary_bytes = $selfSummary.Bytes
            candidate_binary_sha256 = ('c' * 64)
            console_bin_sha256 = ('d' * 64); console_base_sha256 = ('e' * 64)
            teamengine_common_libs_sha256 = ('f' * 64); ctl_zip_sha256 = ('1' * 64)
            deps_zip_sha256 = ('2' * 64)
        }
        $selfManifestPath = Join-Path $suiteDirectory 'execution-manifest.json'
        Write-CreateNewUtf8 -Path $selfManifestPath `
            -Body ((($selfManifest | ConvertTo-Json -Depth 8) -replace "`r", '') + "`n")
        $record = Assert-ExecutionManifest -SuiteDirectory $suiteDirectory `
            -SuiteId $requiredSuites[0] -ExecutionContract ([pscustomobject]@{ report_id = 'CITE-SELF' }) `
            -SuitePin ([pscustomobject]@{ suite_version = '1.0'; suite_commit = ('b' * 40) }) `
            -ExpectedResult ([pscustomobject]@{ total = 3; passed = 2; skipped = 1 }) `
            -ExpectedCandidateBinarySha256 ('c' * 64)
        if ([string]$record.verdict -cne 'pass' -or [long]$record.total -ne 3) {
            throw 'candidate-set self-test did not accept an exact applicable PASS manifest'
        }
        $candidateMismatchRejected = $false
        try {
            Assert-ExecutionManifest -SuiteDirectory $suiteDirectory `
                -SuiteId $requiredSuites[0] `
                -ExecutionContract ([pscustomobject]@{ report_id = 'CITE-SELF' }) `
                -SuitePin ([pscustomobject]@{ suite_version = '1.0'; suite_commit = ('b' * 40) }) `
                -ExpectedResult ([pscustomobject]@{ total = 3; passed = 2; skipped = 1 }) `
                -ExpectedCandidateBinarySha256 ('9' * 64) | Out-Null
        } catch { $candidateMismatchRejected = $true }
        if (-not $candidateMismatchRejected) {
            throw 'candidate-set self-test accepted the wrong candidate binary identity'
        }
        $authenticationMismatchRejected = $false
        try {
            Assert-ExecutionManifest -SuiteDirectory $suiteDirectory `
                -SuiteId $requiredSuites[0] `
                -ExecutionContract ([pscustomobject]@{ report_id = 'CITE-SELF' }) `
                -SuitePin ([pscustomobject]@{ suite_version = '1.0'; suite_commit = ('b' * 40) }) `
                -ExpectedResult ([pscustomobject]@{ total = 3; passed = 2; skipped = 1 }) `
                -ExpectedCandidateBinarySha256 ('c' * 64) `
                -ExpectedAuthenticationIdentity 'isolated-operation-scoped-forwarder' | Out-Null
        } catch { $authenticationMismatchRejected = $true }
        if (-not $authenticationMismatchRejected) {
            throw 'candidate-set self-test accepted the wrong authentication identity'
        }
        $selfManifest.authentication_identity = 'isolated-operation-scoped-forwarder'
        [IO.File]::WriteAllText($selfManifestPath,
            ((($selfManifest | ConvertTo-Json -Depth 8) -replace "`r", '') + "`n"),
            [Text.UTF8Encoding]::new($false))
        Assert-ExecutionManifest -SuiteDirectory $suiteDirectory `
            -SuiteId $requiredSuites[0] `
            -ExecutionContract ([pscustomobject]@{ report_id = 'CITE-SELF' }) `
            -SuitePin ([pscustomobject]@{ suite_version = '1.0'; suite_commit = ('b' * 40) }) `
            -ExpectedResult ([pscustomobject]@{ total = 3; passed = 2; skipped = 1 }) `
            -ExpectedCandidateBinarySha256 ('c' * 64) `
            -ExpectedAuthenticationIdentity 'isolated-operation-scoped-forwarder' | Out-Null
        $selfManifest.authentication_identity = 'anonymous-read-only'
        $selfManifest.total = 2
        $selfManifest.passed = 1
        $selfManifest.earl_total = 1
        $selfManifest.earl_passed = 0
        [IO.File]::WriteAllText($selfManifestPath,
            ((($selfManifest | ConvertTo-Json -Depth 8) -replace "`r", '') + "`n"),
            [Text.UTF8Encoding]::new($false))
        $underCardinalityRejected = $false
        try {
            Assert-ExecutionManifest -SuiteDirectory $suiteDirectory `
                -SuiteId $requiredSuites[0] `
                -ExecutionContract ([pscustomobject]@{ report_id = 'CITE-SELF' }) `
                -SuitePin ([pscustomobject]@{ suite_version = '1.0'; suite_commit = ('b' * 40) }) `
                -ExpectedResult ([pscustomobject]@{ total = 3; passed = 2; skipped = 1 }) `
                -ExpectedCandidateBinarySha256 ('c' * 64) | Out-Null
        } catch { $underCardinalityRejected = $true }
        if (-not $underCardinalityRejected) {
            throw 'candidate-set self-test accepted a zero-error under-cardinality suite manifest'
        }
        $selfManifest.total = 3
        $selfManifest.passed = 2
        $selfManifest.earl_total = 2
        $selfManifest.earl_passed = 1
        $selfManifest.failed = 1
        [IO.File]::WriteAllText($selfManifestPath,
            ((($selfManifest | ConvertTo-Json -Depth 8) -replace "`r", '') + "`n"),
            [Text.UTF8Encoding]::new($false))
        $manifestRejected = $false
        try {
            Assert-ExecutionManifest -SuiteDirectory $suiteDirectory `
                -SuiteId $requiredSuites[0] -ExecutionContract ([pscustomobject]@{ report_id = 'CITE-SELF' }) `
                -SuitePin ([pscustomobject]@{ suite_version = '1.0'; suite_commit = ('b' * 40) }) `
                -ExpectedResult ([pscustomobject]@{ total = 3; passed = 2; skipped = 1 }) `
                -ExpectedCandidateBinarySha256 ('c' * 64) | Out-Null
        } catch { $manifestRejected = $true }
        if (-not $manifestRejected) { throw 'candidate-set self-test accepted a failing suite manifest' }
        Write-Output 'OGC_CITE_CANDIDATE_SET_MANIFEST_SELF_TEST=PASS'

        [IO.File]::WriteAllBytes($candidatePath, [byte[]](1, 2, 3, 4))
        $candidate = Get-RegularSnapshot -Path $candidatePath -MaximumBytes 1MB -Label 'self-test candidate'
        $staging = Join-Path $temporaryRoot 'staging'
        $output = Join-Path $temporaryRoot 'failure-output'
        [IO.Directory]::CreateDirectory((Join-Path $staging $requiredSuites[0])) | Out-Null
        Write-CreateNewUtf8 -Path (Join-Path $staging $requiredSuites[0] 'preserved.txt') -Body "preserved`n"
        Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
            -FailedSuiteId $requiredSuites[1] -CompletedSuites @($requiredSuites[0]) `
            -CandidateSnapshot $candidate -SourceCommit ('a' * 40) `
            -QualificationCommit ('c' * 40) -Reason 'runner-failed'
        $failure = Read-StrictJson -Path (Join-Path $output 'candidate-set-failure.json') `
            -MaximumBytes 1MB -Label 'self-test failure checkpoint'
        if ([string]$failure.Value.status -cne 'failed' -or [bool]$failure.Value.release_eligible -or
            [bool]$failure.Value.resumable -or [int]$failure.Value.completed_suite_count -ne 1 -or
            -not (Test-Path -LiteralPath (Join-Path $output $requiredSuites[0] 'preserved.txt') -PathType Leaf)) {
            throw 'candidate-set failure checkpoint did not preserve the completed suite'
        }
        $zeroStaging = Join-Path $temporaryRoot 'staging-zero'
        $zeroOutput = Join-Path $temporaryRoot 'failure-output-zero'
        [IO.Directory]::CreateDirectory($zeroStaging) | Out-Null
        Publish-FailureCheckpoint -StagingDirectory $zeroStaging -FinalDirectory $zeroOutput `
            -FailedSuiteId $requiredSuites[0] -CompletedSuites @() `
            -CandidateSnapshot $candidate -SourceCommit ('a' * 40) `
            -QualificationCommit ('c' * 40) -Reason 'runner-failed'
        $zeroFailure = Read-StrictJson -Path (Join-Path $zeroOutput 'candidate-set-failure.json') `
            -MaximumBytes 1MB -Label 'self-test zero-prefix failure checkpoint'
        if ([int]$zeroFailure.Value.completed_suite_count -ne 0 -or
            @($zeroFailure.Value.completed_suite_ids).Count -ne 0 -or
            [string]$zeroFailure.Value.failed_suite_id -cne $requiredSuites[0]) {
            throw 'candidate-set failure checkpoint did not preserve the zero-prefix failure'
        }
        Write-Output 'OGC_CITE_CANDIDATE_SET_ZERO_PREFIX_SELF_TEST=PASS'
        Write-Output 'OGC_CITE_CANDIDATE_SET_FAILURE_PRESERVATION_SELF_TEST=PASS'
        Write-Output 'OGC_CITE_CANDIDATE_SET_SELF_TEST=PASS'
    } finally {
        if (Test-Path -LiteralPath $temporaryRoot) { Remove-Item -LiteralPath $temporaryRoot -Recurse -Force }
    }
}

if ($SelfTest) {
    Invoke-SelfTest
    exit 0
}

foreach ($value in @(
        $ExpectedSourceCommit, $ExpectedQualificationCommit,
        $CandidateBinary, $ExpectedCandidateBinaryDigest,
        $SourcePreparationDirectory, $OutputDirectory
    )) {
    if ([string]::IsNullOrWhiteSpace($value)) {
        throw 'source, candidate, source preparation, and output parameters are required'
    }
}
if (-not (Test-Path -LiteralPath $consoleRunner -PathType Leaf)) {
    throw 'OGC CITE console runner is missing'
}
if ([string]::IsNullOrWhiteSpace($EnvFile)) { $EnvFile = Join-Path $project '.env' }
if (-not (Test-Path -LiteralPath $EnvFile -PathType Leaf)) { throw 'OGC CITE environment file is missing' }
foreach ($dataInput in @(
        [pscustomobject]@{ Value = $CandidateDataDirectory; Label = 'combined candidate data directory' },
        [pscustomobject]@{ Value = $CandidateWfs20DataDirectory; Label = 'WFS 2.0 candidate data directory' }
    )) {
    if ([string]::IsNullOrWhiteSpace([string]$dataInput.Value) -or
        -not [IO.Path]::IsPathFullyQualified([string]$dataInput.Value) -or
        -not (Test-Path -LiteralPath ([string]$dataInput.Value) -PathType Container)) {
        throw "$($dataInput.Label) override is invalid"
    }
    $candidateData = Get-Item -LiteralPath ([string]$dataInput.Value) -Force
    if ($candidateData.LinkType -or
        ($candidateData.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw "$($dataInput.Label) override is invalid"
    }
    if ($dataInput.Label -ceq 'combined candidate data directory') {
        $CandidateDataDirectory = $candidateData.FullName
    } else {
        $CandidateWfs20DataDirectory = $candidateData.FullName
    }
}
if ($CandidateDataDirectory -ceq $CandidateWfs20DataDirectory) {
    throw 'combined and WFS 2.0 candidate data directories must be distinct'
}
if (-not $FullApplicability) {
    throw 'exact OGC candidate set requires the full-applicability profile'
}
if (-not $PrebuiltCandidate) {
    throw 'exact OGC candidate set requires the prebuilt release candidate profile'
}
$attemptLocalInputs = @(
    $CandidateAttemptDirectory,
        $CandidateHistoryPath,
        $CandidateTileCacheDirectory,
        $CandidateStatePath,
        $CandidateWfs20HistoryPath,
        $CandidateWfs20TileCacheDirectory,
        $CandidateWfs20StatePath
)
if (@($attemptLocalInputs | Where-Object { [string]::IsNullOrWhiteSpace([string]$_) }).Count -ne 0) {
    throw 'exact OGC candidate set requires every attempt-local runtime input'
}
$candidateStateParent = Split-Path -Parent $CandidateStatePath
$candidateWfs20StateParent = Split-Path -Parent $CandidateWfs20StatePath
foreach ($input in @(
        [pscustomobject]@{ Path = $CandidateAttemptDirectory; Type = 'Container'; Label = 'candidate attempt' },
        [pscustomobject]@{ Path = $CandidateHistoryPath; Type = 'Leaf'; Label = 'candidate history' },
        [pscustomobject]@{ Path = $CandidateTileCacheDirectory; Type = 'Container'; Label = 'candidate tile cache' },
        [pscustomobject]@{ Path = $candidateStateParent; Type = 'Container'; Label = 'candidate state parent' },
        [pscustomobject]@{ Path = $CandidateWfs20HistoryPath; Type = 'Leaf'; Label = 'WFS 2.0 candidate history' },
        [pscustomobject]@{ Path = $CandidateWfs20TileCacheDirectory; Type = 'Container'; Label = 'WFS 2.0 candidate tile cache' },
        [pscustomobject]@{ Path = $candidateWfs20StateParent; Type = 'Container'; Label = 'WFS 2.0 candidate state parent' }
    )) {
    if ([string]::IsNullOrWhiteSpace([string]$input.Path) -or
        -not [IO.Path]::IsPathFullyQualified([string]$input.Path) -or
        -not (Test-Path -LiteralPath ([string]$input.Path) -PathType ([string]$input.Type))) {
        throw "$($input.Label) input is invalid"
    }
    $item = Get-Item -LiteralPath ([string]$input.Path) -Force
    if ($item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw "$($input.Label) input is linked"
    }
}
$CandidateAttemptDirectory = [IO.Path]::GetFullPath($CandidateAttemptDirectory)
$CandidateHistoryPath = [IO.Path]::GetFullPath($CandidateHistoryPath)
$CandidateTileCacheDirectory = [IO.Path]::GetFullPath($CandidateTileCacheDirectory)
$CandidateStatePath = [IO.Path]::GetFullPath($CandidateStatePath)
$CandidateWfs20HistoryPath = [IO.Path]::GetFullPath($CandidateWfs20HistoryPath)
$CandidateWfs20TileCacheDirectory = [IO.Path]::GetFullPath($CandidateWfs20TileCacheDirectory)
$CandidateWfs20StatePath = [IO.Path]::GetFullPath($CandidateWfs20StatePath)

$candidateSnapshot = Get-RegularSnapshot -Path $CandidateBinary -MaximumBytes 1GB -Label 'candidate binary'
if ($candidateSnapshot.Digest -cne $ExpectedCandidateBinaryDigest) {
    throw 'candidate binary digest differs from the expected digest'
}
$CandidateBinary = $candidateSnapshot.Path
$SourcePreparationDirectory = [IO.Path]::GetFullPath($SourcePreparationDirectory)
$sourceManifestPath = Join-Path $SourcePreparationDirectory `
    'ogc-cite-runner-source-manifest.json'
$sourceManifestSnapshot = Get-RegularSnapshot -Path $sourceManifestPath -MaximumBytes 1MB `
    -Label 'OGC CITE source preparation manifest'
$environmentSnapshot = Get-RegularSnapshot -Path $EnvFile -MaximumBytes 1MB `
    -Label 'OGC CITE environment file'
$executionPolicyRecord = Read-StrictJson -Path $executionPolicyPath -MaximumBytes 1MB `
    -Label 'OGC CITE console execution policy'
$suitePolicyRecord = Read-StrictJson -Path $suitePolicyPath -MaximumBytes 1MB `
    -Label 'OGC CITE suite policy'
$cardinalityPolicyRecord = Read-StrictJson -Path $cardinalityPolicyPath -MaximumBytes 1MB `
    -Label 'OGC CITE full-applicability cardinality policy'
$executionPolicy = $executionPolicyRecord.Value
$suitePolicy = $suitePolicyRecord.Value
if ([string]::IsNullOrWhiteSpace($ReusablePrefixDirectory) -and
    $ExpectedReusableSuiteCount -ne 0) {
    throw 'expected reusable OGC CITE suite count requires a prefix directory'
}
Assert-SuiteSequence -Actual @($executionPolicy.suites | ForEach-Object { $_.suite_id }) `
    -Label 'console execution policy'
Assert-SuiteSequence -Actual @($suitePolicy.reports | ForEach-Object { $_.suite_id }) `
    -Label 'suite pin policy'
Assert-TrackedSourceState -ExpectedCommit $ExpectedQualificationCommit

$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $output) { throw 'OGC CITE candidate-set output already exists' }

if ($ValidateOnly) {
    Assert-SnapshotUnchanged -Snapshot $candidateSnapshot -MaximumBytes 1GB -Label 'candidate binary'
    Assert-SnapshotUnchanged -Snapshot $sourceManifestSnapshot -MaximumBytes 1MB `
        -Label 'OGC CITE source preparation manifest'
    Assert-SnapshotUnchanged -Snapshot $environmentSnapshot -MaximumBytes 1MB `
        -Label 'OGC CITE environment file'
    if (-not [string]::IsNullOrWhiteSpace($ReusablePrefixDirectory)) {
        $validationStaging = Join-Path ([IO.Path]::GetTempPath()) `
            ('tastegeo-ogc-prefix-validation-' + [guid]::NewGuid().ToString('N'))
        [IO.Directory]::CreateDirectory($validationStaging) | Out-Null
        try {
            $prefix = Import-ReusablePrefix -SourceDirectory $ReusablePrefixDirectory `
                -StagingDirectory $validationStaging -CandidateSnapshot $candidateSnapshot `
                -ExpectedSourceCommit $ExpectedSourceCommit -ExecutionPolicy $executionPolicy `
                -SuitePolicy $suitePolicy
            if ($prefix.CompletedSuiteIds.Count -le 0) {
                throw 'reusable OGC CITE prefix is empty'
            }
            if ($prefix.CompletedSuiteIds.Count -ne $ExpectedReusableSuiteCount) {
                throw 'reusable OGC CITE prefix count differs from the expected count'
            }
        } finally {
            if (Test-Path -LiteralPath $validationStaging) {
                Remove-Item -LiteralPath $validationStaging -Recurse -Force
            }
        }
    }
    Assert-TrackedSourceState -ExpectedCommit $ExpectedQualificationCommit
    Write-Output 'OGC_CITE_CANDIDATE_SET_VALIDATE_ONLY=PASS'
    exit 0
}

$parent = Split-Path -Parent $output
[IO.Directory]::CreateDirectory($parent) | Out-Null
$staging = Join-Path $parent ('.ogc-cite-candidate-set-' + [guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($staging) | Out-Null

$completed = [Collections.Generic.List[string]]::new()
$reports = [Collections.Generic.List[object]]::new()
$reusedPrefix = $null
$failedSuite = $null
try {
    if (-not [string]::IsNullOrWhiteSpace($ReusablePrefixDirectory)) {
        $reusedPrefix = Import-ReusablePrefix -SourceDirectory $ReusablePrefixDirectory `
            -StagingDirectory $staging -CandidateSnapshot $candidateSnapshot `
            -ExpectedSourceCommit $ExpectedSourceCommit -ExecutionPolicy $executionPolicy `
            -SuitePolicy $suitePolicy
        if ($reusedPrefix.CompletedSuiteIds.Count -ne $ExpectedReusableSuiteCount) {
            throw 'reusable OGC CITE prefix count differs from the expected count'
        }
        foreach ($suiteId in $reusedPrefix.CompletedSuiteIds) { $completed.Add($suiteId) }
        foreach ($record in $reusedPrefix.Reports) { $reports.Add($record) }
    }
    $firstPendingIndex = $completed.Count
    for ($index = $firstPendingIndex; $index -lt $requiredSuites.Count; $index++) {
        $suiteId = $requiredSuites[$index]
        $failedSuite = $suiteId
        $suiteOutput = Join-Path $staging $suiteId
        try {
            $exitCode = Invoke-ConsoleSuite -SuiteId $suiteId -SuiteOutput $suiteOutput
        } catch {
            Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
                -FailedSuiteId $suiteId -CompletedSuites @($completed) `
                -CandidateSnapshot $candidateSnapshot -SourceCommit $ExpectedSourceCommit `
                -QualificationCommit $ExpectedQualificationCommit `
                -Reason 'runner-failed'
            $staging = $null
            throw "OGC CITE $suiteId runner failed to start or complete; a non-resumable checkpoint was preserved"
        }
        if ($exitCode -ne 0) {
            Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
                -FailedSuiteId $suiteId -CompletedSuites @($completed) `
                -CandidateSnapshot $candidateSnapshot -SourceCommit $ExpectedSourceCommit `
                -QualificationCommit $ExpectedQualificationCommit `
                -Reason 'runner-failed'
            $staging = $null
            throw "OGC CITE $suiteId failed; a non-resumable checkpoint was preserved"
        }
        try {
            Assert-SnapshotUnchanged -Snapshot $candidateSnapshot -MaximumBytes 1GB -Label 'candidate binary'
        } catch {
            Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
                -FailedSuiteId $suiteId -CompletedSuites @($completed) `
                -CandidateSnapshot $candidateSnapshot -SourceCommit $ExpectedSourceCommit `
                -QualificationCommit $ExpectedQualificationCommit `
                -Reason 'candidate-mutated'
            $staging = $null
            throw
        }
        try {
            Assert-TrackedSourceState -ExpectedCommit $ExpectedQualificationCommit
            Assert-SnapshotUnchanged -Snapshot $sourceManifestSnapshot -MaximumBytes 1MB `
                -Label 'OGC CITE source preparation manifest'
            Assert-SnapshotUnchanged -Snapshot $executionPolicyRecord.Snapshot -MaximumBytes 1MB `
                -Label 'OGC CITE console execution policy'
            Assert-SnapshotUnchanged -Snapshot $suitePolicyRecord.Snapshot -MaximumBytes 1MB `
                -Label 'OGC CITE suite policy'
            Assert-SnapshotUnchanged -Snapshot $cardinalityPolicyRecord.Snapshot -MaximumBytes 1MB `
                -Label 'OGC CITE full-applicability cardinality policy'
            Assert-SnapshotUnchanged -Snapshot $environmentSnapshot -MaximumBytes 1MB `
                -Label 'OGC CITE environment file'
        } catch {
            Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
                -FailedSuiteId $suiteId -CompletedSuites @($completed) `
                -CandidateSnapshot $candidateSnapshot -SourceCommit $ExpectedSourceCommit `
                -QualificationCommit $ExpectedQualificationCommit `
                -Reason 'source-mutated'
            $staging = $null
            throw
        }
        $executionContract = @($executionPolicy.suites | Where-Object suite_id -CEQ $suiteId)
        $suitePin = @($suitePolicy.reports | Where-Object suite_id -CEQ $suiteId)
        try {
            if ($executionContract.Count -ne 1 -or $suitePin.Count -ne 1) {
                throw 'suite policy cardinality is invalid'
            }
            $record = Assert-ExecutionManifest -SuiteDirectory $suiteOutput -SuiteId $suiteId `
                -ExecutionContract $executionContract[0] -SuitePin $suitePin[0] `
                -ExpectedResult $expectedSuiteResults[$suiteId] `
                -ExpectedCandidateBinarySha256 $candidateSnapshot.Digest.Substring(7) `
                -ExpectedAuthenticationIdentity $(if ($suiteId -in @('ets-wfs20', 'ets-wmts10')) {
                        'isolated-operation-scoped-forwarder'
                    } else { 'anonymous-read-only' })
        } catch {
            Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
                -FailedSuiteId $suiteId -CompletedSuites @($completed) `
                -CandidateSnapshot $candidateSnapshot -SourceCommit $ExpectedSourceCommit `
                -QualificationCommit $ExpectedQualificationCommit `
                -Reason 'invalid-suite-output'
            $staging = $null
            throw
        }
        $reports.Add($record)
        $completed.Add($suiteId)
    }

    try {
        Assert-SuiteSequence -Actual @($completed) -Label 'completed candidate suite set'
        Assert-SnapshotUnchanged -Snapshot $candidateSnapshot -MaximumBytes 1GB -Label 'candidate binary'
        Assert-SnapshotUnchanged -Snapshot $sourceManifestSnapshot -MaximumBytes 1MB `
            -Label 'OGC CITE source preparation manifest'
        Assert-SnapshotUnchanged -Snapshot $executionPolicyRecord.Snapshot -MaximumBytes 1MB `
            -Label 'OGC CITE console execution policy'
        Assert-SnapshotUnchanged -Snapshot $suitePolicyRecord.Snapshot -MaximumBytes 1MB `
            -Label 'OGC CITE suite policy'
        Assert-SnapshotUnchanged -Snapshot $cardinalityPolicyRecord.Snapshot -MaximumBytes 1MB `
            -Label 'OGC CITE full-applicability cardinality policy'
        Assert-SnapshotUnchanged -Snapshot $environmentSnapshot -MaximumBytes 1MB `
            -Label 'OGC CITE environment file'
        Assert-TrackedSourceState -ExpectedCommit $ExpectedQualificationCommit

        $manifest = [ordered]@{
            schema_version = 1
            status = 'pass'
            release_eligible = $false
            source_commit = $ExpectedSourceCommit
            qualification_commit = $ExpectedQualificationCommit
            candidate_binary_bytes = $candidateSnapshot.Bytes
            candidate_binary_sha256 = $candidateSnapshot.Digest
            source_preparation_manifest_sha256 = $sourceManifestSnapshot.Digest
            console_execution_policy_sha256 = $executionPolicyRecord.Snapshot.Digest
            suite_policy_sha256 = $suitePolicyRecord.Snapshot.Digest
            cardinality_policy_sha256 = $cardinalityPolicyRecord.Snapshot.Digest
            environment_file_materialized = $false
            reused_suite_count = $(if ($null -eq $reusedPrefix) { 0 } else {
                    $reusedPrefix.CompletedSuiteIds.Count
                })
            reused_failure_checkpoint_sha256 = $(if ($null -eq $reusedPrefix) { $null } else {
                    $reusedPrefix.CheckpointDigest
                })
            reused_qualification_commit = $(if ($null -eq $reusedPrefix) { $null } else {
                    $reusedPrefix.QualificationCommit
                })
            first_executed_suite_id = $(if ($firstPendingIndex -lt $requiredSuites.Count) {
                    $requiredSuites[$firstPendingIndex]
                } else { $null })
            executed_suite_count = $requiredSuites.Count - $firstPendingIndex
            required_suite_count = $requiredSuites.Count
            completed_suite_count = $completed.Count
            suite_ids = @($completed)
            reports = @($reports)
        }
        Write-CreateNewUtf8 -Path (Join-Path $staging 'candidate-set-manifest.json') `
            -Body ((($manifest | ConvertTo-Json -Depth 12) -replace "`r", '') + "`n")
        [IO.Directory]::Move($staging, $output)
        $staging = $null
    } catch {
        if ($null -ne $staging -and (Test-Path -LiteralPath $staging) -and
            -not (Test-Path -LiteralPath $output)) {
            $successManifest = Join-Path $staging 'candidate-set-manifest.json'
            if (Test-Path -LiteralPath $successManifest -PathType Leaf) {
                Remove-Item -LiteralPath $successManifest -Force
            }
            Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
                -FailedSuiteId 'candidate-set-finalization' -CompletedSuites @($completed) `
                -CandidateSnapshot $candidateSnapshot -SourceCommit $ExpectedSourceCommit `
                -QualificationCommit $ExpectedQualificationCommit `
                -Reason 'finalization-failed'
            $staging = $null
        }
        throw
    }
    Write-Output "OGC_CITE_CANDIDATE_SET_REUSED_SUITE_COUNT=$firstPendingIndex"
    Write-Output "OGC_CITE_CANDIDATE_SET_EXECUTED_SUITE_COUNT=$($requiredSuites.Count - $firstPendingIndex)"
    Write-Output 'OGC_CITE_CANDIDATE_SET_SUITE_COUNT=7'
    Write-Output 'OGC_CITE_CANDIDATE_SET_GATE=PASS'
} finally {
    if ($null -ne $staging -and (Test-Path -LiteralPath $staging)) {
        Remove-Item -LiteralPath $staging -Recurse -Force
    }
}
