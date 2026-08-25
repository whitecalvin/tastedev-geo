param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedRunnerSourceCommit,
    [string]$CandidateBinary,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedCandidateBinaryDigest,
    [string]$CandidateBaseUri,
    [ValidatePattern('^[0-9a-f]{64}$')]
    [string]$CandidateContainerId,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedCandidateImageDigest,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedCandidateRuntimeImageDigest,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedRuntimeArchiveDigest,
    [string]$SourcePreparationDirectory,
    [string]$OutputDirectory,
    [string]$EnvFile,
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
$requiredSuites = @(
    'ets-wms11', 'ets-wms13', 'ets-wfs10', 'ets-wfs11',
    'ets-wfs20', 'ets-wmts10', 'ets-wcs10'
)
$expectedSuiteResults = @{
    'ets-wms11' = [pscustomobject]@{ total = 88; passed = 88; skipped = 0 }
    'ets-wms13' = [pscustomobject]@{ total = 222; passed = 222; skipped = 0 }
    'ets-wfs10' = [pscustomobject]@{ total = 290; passed = 290; skipped = 0 }
    'ets-wfs11' = [pscustomobject]@{ total = 99; passed = 99; skipped = 0 }
    'ets-wfs20' = [pscustomobject]@{ total = 812; passed = 290; skipped = 522 }
    'ets-wmts10' = [pscustomobject]@{ total = 62; passed = 45; skipped = 17 }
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

function Get-Sha256Text([string]$Text) {
    $bytes = [Text.Encoding]::UTF8.GetBytes($Text)
    try {
        return 'sha256:' + [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    } finally { [Array]::Clear($bytes, 0, $bytes.Length) }
}

function Get-StrictLoopbackBaseUri([string]$Value) {
    $uri = $null
    $address = $null
    if ([string]::IsNullOrWhiteSpace($Value) -or
        -not [Uri]::TryCreate($Value, [UriKind]::Absolute, [ref]$uri) -or
        [string]$uri.Scheme -cne 'http' -or
        -not [string]::IsNullOrEmpty($uri.UserInfo) -or
        -not [string]::IsNullOrEmpty($uri.Query) -or
        -not [string]::IsNullOrEmpty($uri.Fragment) -or
        [string]$uri.AbsolutePath -cne '/' -or
        -not [Net.IPAddress]::TryParse($uri.Host, [ref]$address) -or
        -not [Net.IPAddress]::IsLoopback($address)) {
        throw 'external candidate URI is not a strict loopback HTTP authority'
    }
    return $uri
}

function Get-ExternalContainerIdentityFromDocument {
    param(
        $Document,
        [string]$ContainerId,
        [string]$ImageConfigDigest,
        [string]$RuntimeImageDigest,
        [string]$RuntimeArchiveDigest,
        [string]$BaseUri
    )
    $uri = Get-StrictLoopbackBaseUri $BaseUri
    $bindings = @($Document.NetworkSettings.Ports.'8081/tcp')
    $hostAddress = $null
    $mounts = @($Document.Mounts | Where-Object { [string]$_.Destination -ceq '/data' })
    $capDrop = @($Document.HostConfig.CapDrop | ForEach-Object { ([string]$_).ToUpperInvariant() })
    $security = @($Document.HostConfig.SecurityOpt | ForEach-Object { [string]$_ })
    $tmpfs = [string]$Document.HostConfig.Tmpfs.'/tmp'
    if ([string]$Document.Id -cne $ContainerId -or
        [string]$Document.Image -cne $RuntimeImageDigest -or
        -not [bool]$Document.State.Running -or
        [string]$Document.Config.User -cne '10001:10001' -or
        -not [bool]$Document.HostConfig.ReadonlyRootfs -or
        $capDrop.Count -ne 1 -or $capDrop[0] -cne 'ALL' -or
        @($security | Where-Object { $_ -match '^no-new-privileges(?::true)?$' }).Count -ne 1 -or
        $tmpfs -notmatch '(^|,)rw(,|$)' -or $tmpfs -notmatch '(^|,)nosuid(,|$)' -or
        $tmpfs -notmatch '(^|,)nodev(,|$)' -or
        $mounts.Count -ne 1 -or [bool]$mounts[0].RW -or
        $bindings.Count -ne 1 -or
        -not [Net.IPAddress]::TryParse([string]$bindings[0].HostIp, [ref]$hostAddress) -or
        -not [Net.IPAddress]::IsLoopback($hostAddress) -or
        [int]$bindings[0].HostPort -ne [int]$uri.Port -or
        [string]$Document.HostConfig.RestartPolicy.Name -notin @('', 'no')) {
        throw 'external candidate container does not satisfy the restricted runtime contract'
    }
    $record = [ordered]@{
        schema_version = 1
        execution_mode = 'external-loopback'
        candidate_image_digest = $ImageConfigDigest
        candidate_runtime_image_digest = $RuntimeImageDigest
        runtime_archive_digest = $RuntimeArchiveDigest
        container_id_digest = Get-Sha256Text $ContainerId
        container_port = 8081
        non_root = $true
        read_only_root = $true
        cap_drop_all = $true
        no_new_privileges = $true
        data_dir_read_only = $true
        loopback_published = $true
        secret_values_materialized = $false
        endpoint_values_materialized = $false
    }
    $json = ($record | ConvertTo-Json -Depth 8 -Compress) -replace "`r", ''
    [pscustomobject]@{
        Mode = 'external-loopback'
        Bytes = [long]0
        Digest = $ImageConfigDigest
        RuntimeImageDigest = $RuntimeImageDigest
        RuntimeArchiveDigest = $RuntimeArchiveDigest
        IdentityDigest = Get-Sha256Text $json
        Record = [pscustomobject]$record
        ContainerId = $ContainerId
        BaseUri = $uri.GetLeftPart([UriPartial]::Authority)
    }
}

function Get-ExternalContainerIdentity {
    param(
        [string]$ContainerId,
        [string]$ImageConfigDigest,
        [string]$RuntimeImageDigest,
        [string]$RuntimeArchiveDigest,
        [string]$BaseUri
    )
    $raw = (& docker container inspect $ContainerId 2>$null | Out-String)
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($raw)) {
        throw 'external candidate container inspection failed'
    }
    $documents = @($raw | ConvertFrom-Json -Depth 32)
    if ($documents.Count -ne 1) { throw 'external candidate container identity is ambiguous' }
    Get-ExternalContainerIdentityFromDocument $documents[0] $ContainerId $ImageConfigDigest `
        $RuntimeImageDigest $RuntimeArchiveDigest $BaseUri
}

function Assert-CandidateUnchanged($Identity) {
    if ([string]$Identity.Mode -ceq 'owned-binary') {
        Assert-SnapshotUnchanged -Snapshot $Identity -MaximumBytes 1GB -Label 'candidate binary'
        return
    }
    $current = Get-ExternalContainerIdentity $Identity.ContainerId $Identity.Digest `
        $Identity.RuntimeImageDigest $Identity.RuntimeArchiveDigest $Identity.BaseUri
    if ([string]$current.IdentityDigest -cne [string]$Identity.IdentityDigest) {
        throw 'external candidate runtime identity changed during the OGC CITE candidate set'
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
        $ExpectedResult, [string]$ExpectedExecutionMode)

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
    if ([int]$manifest.schema_version -ne 1 -or
        [string]$manifest.suite_id -cne $SuiteId -or
        [string]$manifest.report_id -cne [string]$ExecutionContract.report_id -or
        [string]$manifest.suite_version -cne [string]$SuitePin.suite_version -or
        [string]$manifest.suite_commit -cne [string]$SuitePin.suite_commit -or
        [string]$manifest.target -cne 'candidate' -or
        [string]$manifest.candidate_execution_mode -cne $ExpectedExecutionMode -or
        [string]$manifest.authentication_identity -cne 'anonymous-read-only' -or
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
        execution_manifest_path = "$SuiteId/execution-manifest.json"
        execution_manifest_bytes = $manifestRecord.Snapshot.Bytes
        execution_manifest_sha256 = $manifestRecord.Snapshot.Digest
        report_path = "$SuiteId/earl-results.rdf"
        report_bytes = $report.Bytes
        report_sha256 = $report.Digest
        summary_path = "$SuiteId/ctl-summary.xml"
        summary_bytes = $summary.Bytes
        summary_sha256 = $summary.Digest
        total = [long]$manifest.total
        passed = [long]$manifest.passed
        skipped = [long]$manifest.skipped
        verdict = 'pass'
    }
}

function Invoke-ConsoleSuite {
    param([string]$SuiteId, [string]$SuiteOutput)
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
            '-SourcePreparationDirectory', $SourcePreparationDirectory,
            '-OutputDirectory', $consoleOutput,
            '-StartupTimeoutSeconds', [string]$StartupTimeoutSeconds
        )) { [void]$start.ArgumentList.Add($argument) }
    if ($externalCandidate) {
        [void]$start.ArgumentList.Add('-CandidateBaseUri')
        [void]$start.ArgumentList.Add($candidateIdentity.BaseUri)
    } else {
        [void]$start.ArgumentList.Add('-CandidateBinary')
        [void]$start.ArgumentList.Add($CandidateBinary)
    }
    if (-not [string]::IsNullOrWhiteSpace($EnvFile)) {
        [void]$start.ArgumentList.Add('-EnvFile')
        [void]$start.ArgumentList.Add($EnvFile)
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
        schema_version = if ([string]$CandidateSnapshot.Mode -ceq 'external-loopback') { 2 } else { 1 }
        status = 'failed'
        release_eligible = $false
        source_commit = $SourceCommit
        runner_source_commit = $ExpectedRunnerSourceCommit
        candidate_execution_mode = [string]$CandidateSnapshot.Mode
        candidate_runtime_identity_digest = [string]$CandidateSnapshot.IdentityDigest
        required_suite_count = $requiredSuites.Count
        completed_suite_count = $CompletedSuites.Count
        completed_suite_ids = @($CompletedSuites)
        failed_suite_id = $FailedSuiteId
        reason = $Reason
        resumable = $false
    }
    if ([string]$CandidateSnapshot.Mode -ceq 'external-loopback') {
        $checkpoint.candidate_image_digest = [string]$CandidateSnapshot.Digest
        $checkpoint.candidate_runtime_image_digest = [string]$CandidateSnapshot.RuntimeImageDigest
        $checkpoint.runtime_archive_digest = [string]$CandidateSnapshot.RuntimeArchiveDigest
        $checkpoint.runtime_identity = $CandidateSnapshot.Record
    } else {
        $checkpoint.candidate_binary_bytes = $CandidateSnapshot.Bytes
        $checkpoint.candidate_binary_sha256 = $CandidateSnapshot.Digest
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
        $candidate | Add-Member -NotePropertyName Mode -NotePropertyValue 'owned-binary'
        $candidate | Add-Member -NotePropertyName IdentityDigest -NotePropertyValue $candidate.Digest
        [IO.File]::WriteAllBytes($candidatePath, [byte[]](4, 3, 2, 1))
        $mutationRejected = $false
        try { Assert-SnapshotUnchanged -Snapshot $candidate -MaximumBytes 1MB -Label 'self-test candidate' } catch {
            $mutationRejected = $true
        }
        if (-not $mutationRejected) { throw 'candidate-set self-test accepted same-length candidate mutation' }
        Write-Output 'OGC_CITE_CANDIDATE_SET_MUTATION_SELF_TEST=PASS'

        $containerId = 'c' * 64
        $imageDigest = 'sha256:' + ('d' * 64)
        $runtimeImageDigest = 'sha256:' + ('f' * 64)
        $archiveDigest = 'sha256:' + ('e' * 64)
        $containerDocument = [pscustomobject]@{
            Id = $containerId; Image = $runtimeImageDigest
            State = [pscustomobject]@{ Running = $true }
            Config = [pscustomobject]@{ User = '10001:10001' }
            HostConfig = [pscustomobject]@{
                ReadonlyRootfs = $true; CapDrop = @('ALL')
                SecurityOpt = @('no-new-privileges:true')
                Tmpfs = [pscustomobject]@{ '/tmp' = 'rw,nosuid,nodev,size=64m' }
                RestartPolicy = [pscustomobject]@{ Name = 'no' }
            }
            NetworkSettings = [pscustomobject]@{
                Ports = [pscustomobject]@{
                    '8081/tcp' = @([pscustomobject]@{ HostIp = '127.0.0.1'; HostPort = '49123' })
                }
            }
            Mounts = @([pscustomobject]@{ Destination = '/data'; RW = $false })
        }
        $externalIdentity = Get-ExternalContainerIdentityFromDocument $containerDocument `
            $containerId $imageDigest $runtimeImageDigest $archiveDigest `
            'http://127.0.0.1:49123/'
        if ([string]$externalIdentity.Mode -cne 'external-loopback' -or
            [string]$externalIdentity.Digest -cne $imageDigest -or
            [string]$externalIdentity.RuntimeImageDigest -cne $runtimeImageDigest -or
            [string]$externalIdentity.IdentityDigest -notmatch '^sha256:[0-9a-f]{64}$') {
            throw 'candidate-set external identity self-test did not bind the runtime'
        }
        $containerDocument.HostConfig.ReadonlyRootfs = $false
        $externalRejected = $false
        try {
            Get-ExternalContainerIdentityFromDocument $containerDocument $containerId `
                $imageDigest $runtimeImageDigest $archiveDigest `
                'http://127.0.0.1:49123/' | Out-Null
        } catch { $externalRejected = $true }
        if (-not $externalRejected) {
            throw 'candidate-set external identity self-test accepted a writable root'
        }
        Write-Output 'OGC_CITE_CANDIDATE_SET_EXTERNAL_IDENTITY_SELF_TEST=PASS'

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
            candidate_execution_mode = 'owned-binary'
            authentication_identity = 'anonymous-read-only'; target_url_materialized = $false
            exit_code = 0; official_suite_passed = $true; total = 3; passed = 2
            failed = 0; inherited_failure = 0; not_tested = 0; skipped = 1
            warning = 0; best_practice = 0; earl_total = 2; earl_passed = 1
            earl_failed = 0; earl_skipped = 1; verdict = 'pass'; release_eligible = $false
            report_sha256 = $selfReport.Digest.Substring(7); report_bytes = $selfReport.Bytes
            summary_sha256 = $selfSummary.Digest.Substring(7); summary_bytes = $selfSummary.Bytes
        }
        $selfManifestPath = Join-Path $suiteDirectory 'execution-manifest.json'
        Write-CreateNewUtf8 -Path $selfManifestPath `
            -Body ((($selfManifest | ConvertTo-Json -Depth 8) -replace "`r", '') + "`n")
        $record = Assert-ExecutionManifest -SuiteDirectory $suiteDirectory `
            -SuiteId $requiredSuites[0] -ExecutionContract ([pscustomobject]@{ report_id = 'CITE-SELF' }) `
            -SuitePin ([pscustomobject]@{ suite_version = '1.0'; suite_commit = ('b' * 40) }) `
            -ExpectedResult ([pscustomobject]@{ total = 3; passed = 2; skipped = 1 }) `
            -ExpectedExecutionMode 'owned-binary'
        if ([string]$record.verdict -cne 'pass' -or [long]$record.total -ne 3) {
            throw 'candidate-set self-test did not accept an exact applicable PASS manifest'
        }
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
                -ExpectedExecutionMode 'owned-binary' | Out-Null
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
                -ExpectedExecutionMode 'owned-binary' | Out-Null
        } catch { $manifestRejected = $true }
        if (-not $manifestRejected) { throw 'candidate-set self-test accepted a failing suite manifest' }
        Write-Output 'OGC_CITE_CANDIDATE_SET_MANIFEST_SELF_TEST=PASS'

        [IO.File]::WriteAllBytes($candidatePath, [byte[]](1, 2, 3, 4))
        $candidate = Get-RegularSnapshot -Path $candidatePath -MaximumBytes 1MB -Label 'self-test candidate'
        $candidate | Add-Member -NotePropertyName Mode -NotePropertyValue 'owned-binary'
        $candidate | Add-Member -NotePropertyName IdentityDigest -NotePropertyValue $candidate.Digest
        $staging = Join-Path $temporaryRoot 'staging'
        $output = Join-Path $temporaryRoot 'failure-output'
        [IO.Directory]::CreateDirectory((Join-Path $staging $requiredSuites[0])) | Out-Null
        Write-CreateNewUtf8 -Path (Join-Path $staging $requiredSuites[0] 'preserved.txt') -Body "preserved`n"
        Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
            -FailedSuiteId $requiredSuites[1] -CompletedSuites @($requiredSuites[0]) `
            -CandidateSnapshot $candidate -SourceCommit ('a' * 40) -Reason 'runner-failed'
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
            -CandidateSnapshot $candidate -SourceCommit ('a' * 40) -Reason 'runner-failed'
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

if ([string]::IsNullOrWhiteSpace($ExpectedRunnerSourceCommit)) {
    $ExpectedRunnerSourceCommit = $ExpectedSourceCommit
}

$externalValues = @(
    $CandidateBaseUri, $CandidateContainerId, $ExpectedCandidateImageDigest,
    $ExpectedCandidateRuntimeImageDigest, $ExpectedRuntimeArchiveDigest
)
$externalCandidate = @($externalValues | Where-Object {
        -not [string]::IsNullOrWhiteSpace($_)
    }).Count -gt 0
foreach ($value in @($ExpectedSourceCommit, $SourcePreparationDirectory, $OutputDirectory)) {
    if ([string]::IsNullOrWhiteSpace($value)) {
        throw 'source, source preparation, and output parameters are required'
    }
}
if ($externalCandidate) {
    if (@($externalValues | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0 -or
        -not [string]::IsNullOrWhiteSpace($CandidateBinary) -or
        -not [string]::IsNullOrWhiteSpace($ExpectedCandidateBinaryDigest)) {
        throw 'external candidate identity arguments are incomplete or conflict with an owned binary'
    }
} elseif ([string]::IsNullOrWhiteSpace($CandidateBinary) -or
    [string]::IsNullOrWhiteSpace($ExpectedCandidateBinaryDigest)) {
    throw 'owned candidate binary arguments are incomplete'
}
if (-not (Test-Path -LiteralPath $consoleRunner -PathType Leaf)) {
    throw 'OGC CITE console runner is missing'
}
if ([string]::IsNullOrWhiteSpace($EnvFile)) { $EnvFile = Join-Path $project '.env' }
if (-not (Test-Path -LiteralPath $EnvFile -PathType Leaf)) { throw 'OGC CITE environment file is missing' }

$candidateSnapshot = if ($externalCandidate) {
    Get-ExternalContainerIdentity $CandidateContainerId $ExpectedCandidateImageDigest `
        $ExpectedCandidateRuntimeImageDigest $ExpectedRuntimeArchiveDigest $CandidateBaseUri
} else {
    $snapshot = Get-RegularSnapshot -Path $CandidateBinary -MaximumBytes 1GB -Label 'candidate binary'
    if ($snapshot.Digest -cne $ExpectedCandidateBinaryDigest) {
        throw 'candidate binary digest differs from the expected digest'
    }
    $snapshot | Add-Member -NotePropertyName Mode -NotePropertyValue 'owned-binary'
    $snapshot | Add-Member -NotePropertyName IdentityDigest -NotePropertyValue $snapshot.Digest
    $CandidateBinary = $snapshot.Path
    $snapshot
}
$candidateIdentity = $candidateSnapshot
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
$executionPolicy = $executionPolicyRecord.Value
$suitePolicy = $suitePolicyRecord.Value
Assert-SuiteSequence -Actual @($executionPolicy.suites | ForEach-Object { $_.suite_id }) `
    -Label 'console execution policy'
Assert-SuiteSequence -Actual @($suitePolicy.reports | ForEach-Object { $_.suite_id }) `
    -Label 'suite pin policy'
Assert-TrackedSourceState -ExpectedCommit $ExpectedRunnerSourceCommit

$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $output) { throw 'OGC CITE candidate-set output already exists' }

if ($ValidateOnly) {
    Assert-CandidateUnchanged $candidateSnapshot
    Assert-SnapshotUnchanged -Snapshot $sourceManifestSnapshot -MaximumBytes 1MB `
        -Label 'OGC CITE source preparation manifest'
    Assert-SnapshotUnchanged -Snapshot $environmentSnapshot -MaximumBytes 1MB `
        -Label 'OGC CITE environment file'
    Assert-TrackedSourceState -ExpectedCommit $ExpectedRunnerSourceCommit
    Write-Output 'OGC_CITE_CANDIDATE_SET_VALIDATE_ONLY=PASS'
    exit 0
}

$parent = Split-Path -Parent $output
[IO.Directory]::CreateDirectory($parent) | Out-Null
$staging = Join-Path $parent ('.ogc-cite-candidate-set-' + [guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($staging) | Out-Null

$completed = [Collections.Generic.List[string]]::new()
$reports = [Collections.Generic.List[object]]::new()
$failedSuite = $null
try {
    for ($index = 0; $index -lt $requiredSuites.Count; $index++) {
        $suiteId = $requiredSuites[$index]
        $failedSuite = $suiteId
        $suiteOutput = Join-Path $staging $suiteId
        try {
            $exitCode = Invoke-ConsoleSuite -SuiteId $suiteId -SuiteOutput $suiteOutput
        } catch {
            Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
                -FailedSuiteId $suiteId -CompletedSuites @($completed) `
                -CandidateSnapshot $candidateSnapshot -SourceCommit $ExpectedSourceCommit `
                -Reason 'runner-failed'
            $staging = $null
            throw "OGC CITE $suiteId runner failed to start or complete; a non-resumable checkpoint was preserved"
        }
        if ($exitCode -ne 0) {
            Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
                -FailedSuiteId $suiteId -CompletedSuites @($completed) `
                -CandidateSnapshot $candidateSnapshot -SourceCommit $ExpectedSourceCommit `
                -Reason 'runner-failed'
            $staging = $null
            throw "OGC CITE $suiteId failed; a non-resumable checkpoint was preserved"
        }
        try {
            Assert-CandidateUnchanged $candidateSnapshot
        } catch {
            Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
                -FailedSuiteId $suiteId -CompletedSuites @($completed) `
                -CandidateSnapshot $candidateSnapshot -SourceCommit $ExpectedSourceCommit `
                -Reason 'candidate-mutated'
            $staging = $null
            throw
        }
        try {
            Assert-TrackedSourceState -ExpectedCommit $ExpectedRunnerSourceCommit
            Assert-SnapshotUnchanged -Snapshot $sourceManifestSnapshot -MaximumBytes 1MB `
                -Label 'OGC CITE source preparation manifest'
            Assert-SnapshotUnchanged -Snapshot $executionPolicyRecord.Snapshot -MaximumBytes 1MB `
                -Label 'OGC CITE console execution policy'
            Assert-SnapshotUnchanged -Snapshot $suitePolicyRecord.Snapshot -MaximumBytes 1MB `
                -Label 'OGC CITE suite policy'
            Assert-SnapshotUnchanged -Snapshot $environmentSnapshot -MaximumBytes 1MB `
                -Label 'OGC CITE environment file'
        } catch {
            Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
                -FailedSuiteId $suiteId -CompletedSuites @($completed) `
                -CandidateSnapshot $candidateSnapshot -SourceCommit $ExpectedSourceCommit `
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
                -ExpectedExecutionMode ([string]$candidateSnapshot.Mode)
        } catch {
            Publish-FailureCheckpoint -StagingDirectory $staging -FinalDirectory $output `
                -FailedSuiteId $suiteId -CompletedSuites @($completed) `
                -CandidateSnapshot $candidateSnapshot -SourceCommit $ExpectedSourceCommit `
                -Reason 'invalid-suite-output'
            $staging = $null
            throw
        }
        $reports.Add($record)
        $completed.Add($suiteId)
    }

    try {
        Assert-SuiteSequence -Actual @($completed) -Label 'completed candidate suite set'
        Assert-CandidateUnchanged $candidateSnapshot
        Assert-SnapshotUnchanged -Snapshot $sourceManifestSnapshot -MaximumBytes 1MB `
            -Label 'OGC CITE source preparation manifest'
        Assert-SnapshotUnchanged -Snapshot $executionPolicyRecord.Snapshot -MaximumBytes 1MB `
            -Label 'OGC CITE console execution policy'
        Assert-SnapshotUnchanged -Snapshot $suitePolicyRecord.Snapshot -MaximumBytes 1MB `
            -Label 'OGC CITE suite policy'
        Assert-SnapshotUnchanged -Snapshot $environmentSnapshot -MaximumBytes 1MB `
            -Label 'OGC CITE environment file'
        Assert-TrackedSourceState -ExpectedCommit $ExpectedRunnerSourceCommit

        $manifest = [ordered]@{
            schema_version = if ($externalCandidate) { 2 } else { 1 }
            status = 'pass'
            release_eligible = $false
            source_commit = $ExpectedSourceCommit
            runner_source_commit = $ExpectedRunnerSourceCommit
            candidate_execution_mode = [string]$candidateSnapshot.Mode
            candidate_runtime_identity_digest = [string]$candidateSnapshot.IdentityDigest
            source_preparation_manifest_sha256 = $sourceManifestSnapshot.Digest
            console_execution_policy_sha256 = $executionPolicyRecord.Snapshot.Digest
            suite_policy_sha256 = $suitePolicyRecord.Snapshot.Digest
            environment_file_materialized = $false
            required_suite_count = $requiredSuites.Count
            completed_suite_count = $completed.Count
            suite_ids = @($completed)
            reports = @($reports)
        }
        if ($externalCandidate) {
            $manifest.candidate_image_digest = [string]$candidateSnapshot.Digest
            $manifest.candidate_runtime_image_digest = [string]$candidateSnapshot.RuntimeImageDigest
            $manifest.runtime_archive_digest = [string]$candidateSnapshot.RuntimeArchiveDigest
            $manifest.runtime_identity = $candidateSnapshot.Record
        } else {
            $manifest.candidate_binary_bytes = $candidateSnapshot.Bytes
            $manifest.candidate_binary_sha256 = $candidateSnapshot.Digest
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
                -Reason 'finalization-failed'
            $staging = $null
        }
        throw
    }
    Write-Output 'OGC_CITE_CANDIDATE_SET_SUITE_COUNT=7'
    Write-Output 'OGC_CITE_CANDIDATE_SET_GATE=PASS'
} finally {
    if ($null -ne $staging -and (Test-Path -LiteralPath $staging)) {
        Remove-Item -LiteralPath $staging -Recurse -Force
    }
}
