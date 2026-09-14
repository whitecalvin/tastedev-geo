param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$CandidateImageDigest,
    [string]$EnvironmentIdentityManifestPath,
    [string]$CandidateBinaryPath,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedCandidateBinaryDigest,
    [string]$OutputDirectory,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [switch]$NativeBinaryProfile,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$requiredChecks = @(
    'same-identity', 'postgis-results', 'cancellation-timeout', 'core-services', 'known-differences'
)

function Get-RegularSnapshot([string]$Path, [long]$MaximumBytes, [string]$Label) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or
        $item.Length -gt $MaximumBytes) { throw "$Label is not a bounded regular file" }
    [pscustomobject]@{
        Path = $item.FullName
        Bytes = [long]$item.Length
        Digest = 'sha256:' + (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-SnapshotUnchanged($Snapshot, [long]$MaximumBytes, [string]$Label) {
    $current = Get-RegularSnapshot $Snapshot.Path $MaximumBytes $Label
    if ($current.Bytes -ne $Snapshot.Bytes -or $current.Digest -cne $Snapshot.Digest) {
        throw "$Label changed during differential component assembly"
    }
}

function Assert-HostCompatibleCandidateBinary([string]$Path) {
    $stream = [IO.File]::Open(
        $Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        $header = [byte[]]::new(64)
        $read = 0
        while ($read -lt $header.Length) {
            $count = $stream.Read($header, $read, $header.Length - $read)
            if ($count -eq 0) { break }
            $read += $count
        }
        if ($IsWindows) {
            if ($read -lt 64 -or $header[0] -ne 0x4d -or $header[1] -ne 0x5a) {
                throw 'candidate binary is not a Windows PE executable'
            }
            $peOffset = [uint32]$header[60] -bor ([uint32]$header[61] -shl 8) -bor `
                ([uint32]$header[62] -shl 16) -bor ([uint32]$header[63] -shl 24)
            if ($peOffset -gt 1MB -or [long]$peOffset + 4 -gt $stream.Length) {
                throw 'candidate binary has an invalid Windows PE header offset'
            }
            $stream.Position = $peOffset
            $signature = [byte[]]::new(4)
            if ($stream.Read($signature, 0, 4) -ne 4 -or
                $signature[0] -ne 0x50 -or $signature[1] -ne 0x45 -or
                $signature[2] -ne 0 -or $signature[3] -ne 0) {
                throw 'candidate binary has an invalid Windows PE signature'
            }
        } elseif ($IsLinux) {
            if ($read -lt 4 -or $header[0] -ne 0x7f -or $header[1] -ne 0x45 -or
                $header[2] -ne 0x4c -or $header[3] -ne 0x46) {
                throw 'candidate binary is not a Linux ELF executable'
            }
        } else {
            throw 'differential component evidence does not support this verifier host'
        }
    } finally {
        $stream.Dispose()
    }
}

function Assert-DifferentialEnvironmentIdentity($Document, [string]$RawText, [string]$SourceCommit) {
    $expectedProperties = @(
        'schema_version', 'source_revision', 'reference_environment_digest',
        'postgis_fixture_digest', 'runner_environment_digest', 'reference_probe_count',
        'postgis_probe_count', 'runner_probe_count', 'secret_values_materialized',
        'endpoint_values_materialized'
    )
    $actualProperties = @($Document.PSObject.Properties.Name | Sort-Object)
    if (($actualProperties -join ',') -cne (($expectedProperties | Sort-Object) -join ',') -or
        [int]$Document.schema_version -ne 1 -or
        [string]$Document.source_revision -cne $SourceCommit -or
        [string]$Document.reference_environment_digest -notmatch '^sha256:[0-9a-f]{64}$' -or
        [string]$Document.postgis_fixture_digest -notmatch '^sha256:[0-9a-f]{64}$' -or
        [string]$Document.runner_environment_digest -notmatch '^sha256:[0-9a-f]{64}$' -or
        [int]$Document.reference_probe_count -ne 4 -or
        [int]$Document.postgis_probe_count -ne 2 -or
        [int]$Document.runner_probe_count -lt 4 -or
        $Document.secret_values_materialized -isnot [bool] -or
        [bool]$Document.secret_values_materialized -or
        $Document.endpoint_values_materialized -isnot [bool] -or
        [bool]$Document.endpoint_values_materialized) {
        throw 'differential environment identity manifest is invalid'
    }
    foreach ($name in $expectedProperties) {
        if ([regex]::Matches($RawText, '"' + [regex]::Escape($name) + '"\s*:').Count -ne 1) {
            throw 'differential environment identity manifest contains duplicate or missing keys'
        }
    }
    return $Document
}

function Write-CanonicalJson($Value, [string]$Path) {
    $json = (($Value | ConvertTo-Json -Depth 16) -replace "`r", '') + "`n"
    [IO.File]::WriteAllText($Path, $json, [Text.UTF8Encoding]::new($false))
}

function Get-AuthenticatedContract($MatrixDocument, $Execution) {
    $cases = @($MatrixDocument.cases | Where-Object id -eq 'DIFF-015')
    $executionCases = @($Execution.case_results | Where-Object id -eq 'DIFF-015')
    if ($cases.Count -ne 1 -or $executionCases.Count -ne 1) {
        throw 'authenticated differential case binding is missing or duplicated'
    }
    $case = $cases[0]
    $executionCase = $executionCases[0]
    $identities = @($case.identities)
    $requests = @($case.request_contract)
    if (($identities -join ',') -cne 'reader,administrator' -or $requests.Count -ne 5) {
        throw 'authenticated differential identity or request contract differs'
    }
    $ids = @($requests | ForEach-Object { [string]$_.id })
    $services = @($requests | ForEach-Object { [string]$_.service } | Sort-Object -Unique)
    $structural = @($requests | Where-Object { [bool]$_.structural })
    if (@($ids | Sort-Object -Unique).Count -ne $ids.Count -or
        ($services -join ',') -cne 'REST,WCS,WFS,WMS,WMTS' -or
        @($structural | Where-Object { [string]$_.operation -cne 'GetCapabilities' }).Count -ne 0 -or
        [int]$case.request_count -ne ($identities.Count * $requests.Count) -or
        [int]$case.structural_comparison_count -ne ($identities.Count * $structural.Count) -or
        [int]$executionCase.request_count -ne [int]$case.request_count) {
        throw 'authenticated differential request detail contract is invalid'
    }
    [pscustomobject]@{ Case = $case; Execution = $executionCase }
}

function Get-PostgisObservation($Postgis) {
    $results = @($Postgis.results | Sort-Object index)
    if ([int]$Postgis.feature_type_count -lt 1 -or
        $results.Count -ne [int]$Postgis.feature_type_count -or
        [int]$Postgis.status_exact -ne $results.Count -or
        [int]$Postgis.content_type_exact -ne $results.Count -or
        [int]$Postgis.matched_exact -ne $results.Count) {
        throw 'PostGIS result observation cardinality is invalid'
    }
    for ($index = 0; $index -lt $results.Count; $index++) {
        $result = $results[$index]
        if ([int]$result.index -ne ($index + 1) -or
            $result.status_exact -isnot [bool] -or -not $result.status_exact -or
            $result.content_type_exact -isnot [bool] -or -not $result.content_type_exact -or
            $result.matched_exact -isnot [bool] -or -not $result.matched_exact -or
            [int]$result.reference_status -lt 100 -or [int]$result.reference_status -gt 599 -or
            [int]$result.candidate_status -lt 100 -or [int]$result.candidate_status -gt 599 -or
            [int]$result.reference_status -ne [int]$result.candidate_status -or
            [string]$result.reference_media -notmatch '^[A-Za-z0-9!#$&^_.+*-]+/[A-Za-z0-9!#$&^_.+*-]+$' -or
            [string]$result.candidate_media -notmatch '^[A-Za-z0-9!#$&^_.+*-]+/[A-Za-z0-9!#$&^_.+*-]+$' -or
            [string]$result.reference_media -cne [string]$result.candidate_media -or
            [string]$result.reference_matched -notmatch '^(?:unknown|[0-9]{1,20})$' -or
            [string]$result.candidate_matched -notmatch '^(?:unknown|[0-9]{1,20})$' -or
            [string]$result.reference_matched -cne [string]$result.candidate_matched) {
            throw 'PostGIS per-result observation is not exact'
        }
    }
    return $results
}

function Get-CancellationObservation($Cancellation) {
    foreach ($side in @('reference', 'candidate')) {
        $observation = $Cancellation.$side
        if ($observation.lock_wait_observed -isnot [bool] -or
            -not $observation.lock_wait_observed -or
            $observation.disconnect_cancellation -isnot [bool] -or
            -not $observation.disconnect_cancellation -or
            $observation.followup_recovered -isnot [bool] -or
            -not $observation.followup_recovered -or
            [string]$observation.early_status -notmatch '^(?:none|[1-5][0-9]{2})$' -or
            [string]$observation.early_failure -notmatch '^(?:none|timeout|cancelled|transport|other)$' -or
            [string]$observation.early_category -notmatch '^[A-Za-z0-9_.-]{1,80}$') {
            throw 'backend cancellation observation is invalid'
        }
    }
    if ([string]$Cancellation.reference.early_status -cne
            [string]$Cancellation.candidate.early_status -or
        [string]$Cancellation.reference.early_failure -cne
            [string]$Cancellation.candidate.early_failure -or
        [string]$Cancellation.reference.early_category -cne
            [string]$Cancellation.candidate.early_category) {
        throw 'backend cancellation early outcome parity differs'
    }
    return $Cancellation
}

function Write-OutputSet {
    param(
        [string]$Directory,
        [string]$SourceCommit,
        [string]$ImageDigest,
        [string]$ReferenceDigest,
        [string]$FixtureDigest,
        [string]$RunnerDigest,
        [string]$BinaryDigest,
        [string]$MatrixDigest,
        [string]$KnownDifferencesDigest,
        $Execution,
        $Postgis,
        $Cancellation,
        $KnownDifferences,
        $MatrixDocument,
        $KnownDocument,
        $EnvironmentIdentity
    )
    $authenticated = Get-AuthenticatedContract $MatrixDocument $Execution
    $postgisResults = Get-PostgisObservation $Postgis
    $cancellationObservation = Get-CancellationObservation $Cancellation
    if (Test-Path -LiteralPath $Directory) {
        throw 'differential component output directory already exists'
    }
    [IO.Directory]::CreateDirectory($Directory) | Out-Null
    $artifacts = Join-Path $Directory 'artifacts'
    [IO.Directory]::CreateDirectory($artifacts) | Out-Null
    $payloads = [ordered]@{
        'same-identity' = [ordered]@{
            schema_version = 1; check_id = 'same-identity'; decision = 'pass'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            reference_environment_digest = $ReferenceDigest
            postgis_fixture_digest = $FixtureDigest; runner_environment_digest = $RunnerDigest
            candidate_binary_digest = $BinaryDigest
            matrix_digest = $MatrixDigest; known_differences_digest = $KnownDifferencesDigest
            environment_identity = $EnvironmentIdentity
            case_id = 'DIFF-015'; request_count = [int]$authenticated.Case.request_count
            structural_comparison_count = [int]$authenticated.Case.structural_comparison_count
            case_contract = $authenticated.Case
            execution_case = $authenticated.Execution
            matrix_execution_digest = [string]$Execution.execution_digest
        }
        'postgis-results' = [ordered]@{
            schema_version = 1; check_id = 'postgis-results'; decision = 'pass'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            candidate_binary_digest = $BinaryDigest
            reference_environment_digest = $ReferenceDigest
            postgis_fixture_digest = $FixtureDigest
            environment_identity = $EnvironmentIdentity
            feature_type_count = [int]$Postgis.feature_type_count
            status_exact = [int]$Postgis.status_exact
            content_type_exact = [int]$Postgis.content_type_exact
            matched_exact = [int]$Postgis.matched_exact
            results = @($postgisResults)
        }
        'cancellation-timeout' = [ordered]@{
            schema_version = 1; check_id = 'cancellation-timeout'; decision = 'pass'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            candidate_binary_digest = $BinaryDigest
            reference_environment_digest = $ReferenceDigest
            case_id = 'DIFF-016'; request_count = 4
            case_contract = @($MatrixDocument.cases | Where-Object id -eq 'DIFF-016')[0]
            execution_case = @($Execution.case_results | Where-Object id -eq 'DIFF-016')[0]
            matrix_execution_digest = [string]$Execution.execution_digest
            observation = $cancellationObservation
        }
        'core-services' = [ordered]@{
            schema_version = 1; check_id = 'core-services'; decision = 'pass'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            candidate_binary_digest = $BinaryDigest
            case_count = [int]$Execution.case_count
            request_count = [int]$Execution.request_count
            case_ids = @($Execution.case_ids)
            matrix_schema_version = [uint16]$MatrixDocument.schema_version
            matrix_profile = [string]$MatrixDocument.profile
            matrix_release_evidence = [bool]$MatrixDocument.release_evidence
            matrix_cases = @($MatrixDocument.cases | Sort-Object id)
            execution_cases = @($Execution.case_results | Sort-Object id)
            matrix_digest = $MatrixDigest
            matrix_execution_digest = [string]$Execution.execution_digest
        }
        'known-differences' = [ordered]@{
            schema_version = 1; check_id = 'known-differences'; decision = 'pass'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            candidate_binary_digest = $BinaryDigest
            policy_digest = $KnownDifferencesDigest
            approved_count = [int]$KnownDifferences.approved_count
            pending_count = [int]$KnownDifferences.pending_count
            resolved_ids = @($KnownDifferences.resolved_ids)
            policy_records = [ordered]@{
                schema_version = [uint16]$KnownDocument.schema_version
                profile = [string]$KnownDocument.profile
                approved = @($KnownDocument.approved)
                pending = @($KnownDocument.pending)
                resolved = @($KnownDocument.resolved)
            }
        }
    }
    if ([string]::IsNullOrWhiteSpace($ImageDigest)) {
        foreach ($payload in $payloads.Values) {
            [void]$payload.Remove('candidate_image_digest')
        }
    }
    $checks = @()
    foreach ($checkId in $requiredChecks) {
        $path = Join-Path $artifacts "$checkId.json"
        Write-CanonicalJson $payloads[$checkId] $path
        $checks += [ordered]@{
            id = $checkId; decision = 'pass'
            evidence_digest = 'sha256:' + (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
            relative_path = "$checkId.json"
        }
    }
    $componentInput = [ordered]@{
        schema_version = 1; component_id = 'differential-compatibility'
        source_revision = $SourceCommit
    }
    if ([string]::IsNullOrWhiteSpace($ImageDigest)) {
        $componentInput.candidate_binary_digest = $BinaryDigest
    } else {
        $componentInput.candidate_image_digest = $ImageDigest
    }
    $componentInput.checks = $checks
    Write-CanonicalJson $componentInput `
        (Join-Path $Directory 'differential-compatibility-input.json')
}

function Invoke-ComponentGate([string]$Directory) {
    $report = Join-Path $Directory 'differential-compatibility-report.json'
    $output = (& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') `
            -p tastegeo-compat-tests --bin component-evidence-gate -- `
            --input (Join-Path $Directory 'differential-compatibility-input.json') `
            --policy (Join-Path $rust 'docs\release-component-policy.json') `
            --artifact-root (Join-Path $Directory 'artifacts') --output $report 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $report -PathType Leaf)) {
        throw 'differential compatibility component evidence gate failed'
    }
    $document = Get-Content -LiteralPath $report -Raw | ConvertFrom-Json -Depth 16
    if ([string]$document.component_id -cne 'differential-compatibility' -or
        [string]$document.decision -cne 'pass' -or [int]$document.check_count -ne 5) {
        throw 'differential compatibility component report is invalid'
    }
}

function Assert-DifferentialDetailBinding {
    param(
        [string]$Directory,
        $Execution,
        $Postgis,
        $Cancellation,
        $MatrixDocument,
        $KnownDocument,
        $EnvironmentIdentity
    )
    $authenticated = Get-AuthenticatedContract $MatrixDocument $Execution
    $sameIdentity = Get-Content -Raw -LiteralPath `
        (Join-Path $Directory 'artifacts\same-identity.json') | ConvertFrom-Json -Depth 20
    $core = Get-Content -Raw -LiteralPath (Join-Path $Directory 'artifacts\core-services.json') |
        ConvertFrom-Json -Depth 20
    $cancellationArtifact = Get-Content -Raw -LiteralPath `
        (Join-Path $Directory 'artifacts\cancellation-timeout.json') | ConvertFrom-Json -Depth 20
    $postgisArtifact = Get-Content -Raw -LiteralPath `
        (Join-Path $Directory 'artifacts\postgis-results.json') | ConvertFrom-Json -Depth 20
    $known = Get-Content -Raw -LiteralPath `
        (Join-Path $Directory 'artifacts\known-differences.json') | ConvertFrom-Json -Depth 20
    $expectedCases = @($MatrixDocument.cases | Sort-Object id) | ConvertTo-Json -Depth 20 -Compress
    $actualCases = @($core.matrix_cases) | ConvertTo-Json -Depth 20 -Compress
    $expectedExecution = @($Execution.case_results | Sort-Object id) |
        ConvertTo-Json -Depth 20 -Compress
    $actualExecution = @($core.execution_cases) | ConvertTo-Json -Depth 20 -Compress
    $expectedCancellation = @($MatrixDocument.cases | Where-Object id -eq 'DIFF-016')[0] |
        ConvertTo-Json -Depth 20 -Compress
    $actualCancellation = $cancellationArtifact.case_contract | ConvertTo-Json -Depth 20 -Compress
    $expectedPostgis = @(Get-PostgisObservation $Postgis) | ConvertTo-Json -Depth 20 -Compress
    $actualPostgis = @($postgisArtifact.results) | ConvertTo-Json -Depth 20 -Compress
    $expectedCancellationObservation = Get-CancellationObservation $Cancellation |
        ConvertTo-Json -Depth 20 -Compress
    $actualCancellationObservation = $cancellationArtifact.observation |
        ConvertTo-Json -Depth 20 -Compress
    $expectedIdentity = $authenticated.Case | ConvertTo-Json -Depth 20 -Compress
    $actualIdentity = $sameIdentity.case_contract | ConvertTo-Json -Depth 20 -Compress
    $expectedIdentityExecution = $authenticated.Execution | ConvertTo-Json -Depth 20 -Compress
    $actualIdentityExecution = $sameIdentity.execution_case | ConvertTo-Json -Depth 20 -Compress
    $expectedKnown = [ordered]@{
        schema_version = [uint16]$KnownDocument.schema_version
        profile = [string]$KnownDocument.profile
        approved = @($KnownDocument.approved)
        pending = @($KnownDocument.pending)
        resolved = @($KnownDocument.resolved)
    } | ConvertTo-Json -Depth 20 -Compress
    $actualKnown = $known.policy_records | ConvertTo-Json -Depth 20 -Compress
    $expectedEnvironment = $EnvironmentIdentity | ConvertTo-Json -Depth 20 -Compress
    $actualIdentityEnvironment = $sameIdentity.environment_identity |
        ConvertTo-Json -Depth 20 -Compress
    $actualPostgisEnvironment = $postgisArtifact.environment_identity |
        ConvertTo-Json -Depth 20 -Compress
    if ($actualCases -cne $expectedCases -or $actualExecution -cne $expectedExecution -or
        $actualIdentity -cne $expectedIdentity -or
        $actualIdentityExecution -cne $expectedIdentityExecution -or
        [int]$sameIdentity.structural_comparison_count -ne
            [int]$authenticated.Case.structural_comparison_count -or
        $actualPostgis -cne $expectedPostgis -or
        $actualCancellationObservation -cne $expectedCancellationObservation -or
        $actualCancellation -cne $expectedCancellation -or $actualKnown -cne $expectedKnown -or
        $actualIdentityEnvironment -cne $expectedEnvironment -or
        $actualPostgisEnvironment -cne $expectedEnvironment) {
        throw 'differential component case-detail binding differs from accepted inputs'
    }
}

function Get-MarkerInt([string]$Text, [string]$Name) {
    $match = [regex]::Match($Text, "(?m)^$([regex]::Escape($Name))=([0-9]+)\r?$")
    if (-not $match.Success) { throw 'required differential result marker is missing' }
    [int]$match.Groups[1].Value
}

function Get-MarkerText([string]$Text, [string]$Name, [string]$Pattern) {
    $match = [regex]::Match($Text,
        "(?m)^$([regex]::Escape($Name))=($Pattern)\r?$")
    if (-not $match.Success) { throw 'required differential observation marker is missing' }
    return [string]$match.Groups[1].Value
}

if ($SelfTest) {
    $root = Join-Path ([IO.Path]::GetTempPath()) `
        ("tastegeo-differential-component-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    $nativeRoot = $null
    try {
        $matrixDocument = Get-Content -Raw -LiteralPath `
            (Join-Path $rust 'docs\differential-compatibility-matrix.json') | ConvertFrom-Json -Depth 20
        $knownDocument = Get-Content -Raw -LiteralPath `
            (Join-Path $rust 'docs\known-differences-policy.json') | ConvertFrom-Json -Depth 20
        $caseResults = @(
            $matrixDocument.cases | Sort-Object id | ForEach-Object {
                [pscustomobject]@{ id = [string]$_.id; request_count = [int]$_.request_count }
            })
        $execution = [pscustomobject]@{
            case_count = $caseResults.Count
            request_count = [int](($caseResults | Measure-Object request_count -Sum).Sum)
            case_ids = @($caseResults | ForEach-Object { [string]$_.id })
            case_results = $caseResults
            execution_digest = 'sha256:' + ('f' * 64)
        }
        $postgis = [pscustomobject]@{
            feature_type_count = 1; status_exact = 1; content_type_exact = 1; matched_exact = 1
            results = @([pscustomobject]@{
                    index = 1; status_exact = $true; content_type_exact = $true
                    matched_exact = $true; reference_status = 200; candidate_status = 200
                    reference_media = 'application/xml'; candidate_media = 'application/xml'
                    reference_matched = '3'; candidate_matched = '3'
                })
        }
        $cancellationObservation = [pscustomobject]@{
            reference = [pscustomobject]@{
                lock_wait_observed = $true; disconnect_cancellation = $true
                followup_recovered = $true; early_status = 'none'
                early_failure = 'none'; early_category = 'none'
            }
            candidate = [pscustomobject]@{
                lock_wait_observed = $true; disconnect_cancellation = $true
                followup_recovered = $true; early_status = 'none'
                early_failure = 'none'; early_category = 'none'
            }
        }
        $known = [pscustomobject]@{
            approved_count = 0; pending_count = 0; resolved_ids = @('DIFF-009', 'DIFF-016')
        }
        $environmentIdentity = [pscustomobject]@{
            schema_version = 1; source_revision = ('a' * 40)
            reference_environment_digest = 'sha256:' + ('c' * 64)
            postgis_fixture_digest = 'sha256:' + ('d' * 64)
            runner_environment_digest = 'sha256:' + ('e' * 64)
            reference_probe_count = 4; postgis_probe_count = 2; runner_probe_count = 4
            secret_values_materialized = $false; endpoint_values_materialized = $false
        }
        $environmentIdentityText = $environmentIdentity | ConvertTo-Json -Depth 8 -Compress
        Assert-DifferentialEnvironmentIdentity $environmentIdentity $environmentIdentityText `
            ('a' * 40) | Out-Null
        $identityMutationRejected = $false
        $mutatedIdentity = $environmentIdentityText | ConvertFrom-Json -Depth 8
        $mutatedIdentity.endpoint_values_materialized = $true
        try {
            Assert-DifferentialEnvironmentIdentity $mutatedIdentity `
                ($mutatedIdentity | ConvertTo-Json -Depth 8 -Compress) ('a' * 40) | Out-Null
        } catch { $identityMutationRejected = $true }
        if (-not $identityMutationRejected) {
            throw 'differential component self-test accepted endpoint-bearing identity evidence'
        }
        $duplicateIdentityRejected = $false
        $duplicateIdentityText = $environmentIdentityText -replace `
            '"schema_version":1', '"schema_version":1,"schema_version":1'
        try {
            Assert-DifferentialEnvironmentIdentity `
                ($duplicateIdentityText | ConvertFrom-Json -Depth 8) $duplicateIdentityText `
                ('a' * 40) | Out-Null
        } catch { $duplicateIdentityRejected = $true }
        if (-not $duplicateIdentityRejected) {
            throw 'differential component self-test accepted duplicate identity keys'
        }
        $invalidMatrix = Get-Content -Raw -LiteralPath `
            (Join-Path $rust 'docs\differential-compatibility-matrix.json') | ConvertFrom-Json -Depth 20
        @($invalidMatrix.cases | Where-Object id -eq 'DIFF-015')[0].structural_comparison_count = 7
        $invalidRoot = "$root-invalid-details"
        $invalidDetailsRejected = $false
        try {
            Write-OutputSet $invalidRoot ('a' * 40) ('sha256:' + ('b' * 64)) `
                ('sha256:' + ('c' * 64)) ('sha256:' + ('d' * 64)) ('sha256:' + ('e' * 64)) `
                ('sha256:' + ('0' * 64)) `
                ('sha256:' + ('1' * 64)) ('sha256:' + ('2' * 64)) $execution $postgis `
                $cancellationObservation $known `
                $invalidMatrix $knownDocument $environmentIdentity
        } catch { $invalidDetailsRejected = $true }
        if (-not $invalidDetailsRejected -or (Test-Path -LiteralPath $invalidRoot)) {
            throw 'differential component self-test accepted invalid authenticated request details'
        }
        $invalidPostgis = [pscustomobject]@{
            feature_type_count = 1; status_exact = 1; content_type_exact = 1; matched_exact = 1
            results = @([pscustomobject]@{
                    index = 1; status_exact = $true; content_type_exact = $true
                    matched_exact = $false; reference_status = 200; candidate_status = 200
                    reference_media = 'application/xml'; candidate_media = 'application/xml'
                    reference_matched = '3'; candidate_matched = '3'
                })
        }
        $invalidPostgisRoot = "$root-invalid-postgis"
        $invalidPostgisRejected = $false
        try {
            Write-OutputSet $invalidPostgisRoot ('a' * 40) ('sha256:' + ('b' * 64)) `
                ('sha256:' + ('c' * 64)) ('sha256:' + ('d' * 64)) ('sha256:' + ('e' * 64)) `
                ('sha256:' + ('0' * 64)) `
                ('sha256:' + ('1' * 64)) ('sha256:' + ('2' * 64)) $execution $invalidPostgis `
                $cancellationObservation $known $matrixDocument $knownDocument $environmentIdentity
        } catch { $invalidPostgisRejected = $true }
        if (-not $invalidPostgisRejected -or (Test-Path -LiteralPath $invalidPostgisRoot)) {
            throw 'differential component self-test accepted an inexact PostGIS result'
        }
        $invalidCancellation = [pscustomobject]@{
            reference = $cancellationObservation.reference
            candidate = [pscustomobject]@{
                lock_wait_observed = $true; disconnect_cancellation = $true
                followup_recovered = $true; early_status = 'none'
                early_failure = 'none'; early_category = 'different'
            }
        }
        $invalidCancellationRoot = "$root-invalid-cancellation"
        $invalidCancellationRejected = $false
        try {
            Write-OutputSet $invalidCancellationRoot ('a' * 40) ('sha256:' + ('b' * 64)) `
                ('sha256:' + ('c' * 64)) ('sha256:' + ('d' * 64)) ('sha256:' + ('e' * 64)) `
                ('sha256:' + ('0' * 64)) `
                ('sha256:' + ('1' * 64)) ('sha256:' + ('2' * 64)) $execution $postgis `
                $invalidCancellation $known $matrixDocument $knownDocument $environmentIdentity
        } catch { $invalidCancellationRejected = $true }
        if (-not $invalidCancellationRejected -or
            (Test-Path -LiteralPath $invalidCancellationRoot)) {
            throw 'differential component self-test accepted mismatched cancellation observations'
        }
        Write-OutputSet $root ('a' * 40) ('sha256:' + ('b' * 64)) `
            ('sha256:' + ('c' * 64)) ('sha256:' + ('d' * 64)) ('sha256:' + ('e' * 64)) `
            ('sha256:' + ('9' * 64)) `
            ('sha256:' + ('1' * 64)) ('sha256:' + ('2' * 64)) $execution $postgis `
            $cancellationObservation $known `
            $matrixDocument $knownDocument $environmentIdentity
        Invoke-ComponentGate $root
        Assert-DifferentialDetailBinding $root $execution $postgis $cancellationObservation `
            $matrixDocument $knownDocument $environmentIdentity
        $verification = (& (Join-Path $PSScriptRoot 'verify-ssh-component-signature.ps1') -SelfTest `
                -SelfTestComponentId differential-compatibility `
                -SelfTestEvidencePath (Join-Path $root 'differential-compatibility-report.json') `
                2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or
            $verification -notmatch 'EXTERNAL_COMPONENT_SIGNATURE_INPUT_SELF_TEST=PASS' -or
            $verification -notmatch 'COMPONENT_SIGNATURE_RESULT_SELF_TEST=PASS') {
            throw 'differential component report is incompatible with the signature verifier'
        }
        if (@(Get-ChildItem -LiteralPath (Join-Path $root 'artifacts') -File).Count -ne 5) {
            throw 'differential component artifact cardinality is invalid'
        }
        $nativeRoot = "$root-native"
        Write-OutputSet $nativeRoot ('a' * 40) '' `
            ('sha256:' + ('c' * 64)) ('sha256:' + ('d' * 64)) ('sha256:' + ('e' * 64)) `
            ('sha256:' + ('9' * 64)) `
            ('sha256:' + ('1' * 64)) ('sha256:' + ('2' * 64)) $execution $postgis `
            $cancellationObservation $known `
            $matrixDocument $knownDocument $environmentIdentity
        Invoke-ComponentGate $nativeRoot
        $nativeInput = Get-Content -Raw -LiteralPath `
            (Join-Path $nativeRoot 'differential-compatibility-input.json') |
            ConvertFrom-Json -Depth 16
        $nativeReport = Get-Content -Raw -LiteralPath `
            (Join-Path $nativeRoot 'differential-compatibility-report.json') |
            ConvertFrom-Json -Depth 16
        if ($null -ne $nativeInput.candidate_image_digest -or
            [string]$nativeInput.candidate_binary_digest -cne ('sha256:' + ('9' * 64)) -or
            $null -ne $nativeReport.candidate_image_digest -or
            [string]$nativeReport.candidate_binary_digest -cne ('sha256:' + ('9' * 64))) {
            throw 'differential component native binary identity is invalid'
        }
        $nativeReportDigest = (Get-FileHash -LiteralPath `
                (Join-Path $nativeRoot 'differential-compatibility-report.json') `
                -Algorithm SHA256).Hash.ToLowerInvariant()
        $nativeValidation = (& (Join-Path $PSScriptRoot `
                    'test-differential-component-signing-input.ps1') `
                -ComponentDirectory $nativeRoot -ExpectedReportSha256 $nativeReportDigest `
                -ExpectedSourceRevision ('a' * 40) `
                -ExpectedCandidateBinaryDigest ('sha256:' + ('9' * 64)) `
                -PolicyRoot $rust 2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or
            $nativeValidation -notmatch 'DIFFERENTIAL_COMPONENT_SIGNING_INPUT_GATE=PASS') {
            throw 'differential native component is incompatible with signing-input validation'
        }
        $overwriteRejected = $false
        try {
            Write-OutputSet $root ('a' * 40) ('sha256:' + ('b' * 64)) `
                ('sha256:' + ('c' * 64)) ('sha256:' + ('d' * 64)) ('sha256:' + ('e' * 64)) `
                ('sha256:' + ('0' * 64)) `
                ('sha256:' + ('1' * 64)) ('sha256:' + ('2' * 64)) $execution $postgis `
                $cancellationObservation $known `
                $matrixDocument $knownDocument $environmentIdentity
        } catch { $overwriteRejected = $true }
        if (-not $overwriteRejected) { throw 'differential component self-test accepted overwrite' }
        $previousSelfTestBinary = [Environment]::GetEnvironmentVariable(
            'TASTEGEO_DIFF_CANDIDATE_BINARY', 'Process')
        $previousSelfTestDigest = [Environment]::GetEnvironmentVariable(
            'TASTEGEO_DIFF_CANDIDATE_BINARY_SHA256', 'Process')
        $binaryOutput = Join-Path $root 'unexpected-candidate-output'
        $binaryMismatchRejected = $false
        try {
            [Environment]::SetEnvironmentVariable(
                'TASTEGEO_DIFF_CANDIDATE_BINARY', $PSCommandPath, 'Process')
            [Environment]::SetEnvironmentVariable(
                'TASTEGEO_DIFF_CANDIDATE_BINARY_SHA256', ('sha256:' + ('0' * 64)), 'Process')
            $selfTestBinary = Get-RegularSnapshot $PSCommandPath 256MB 'candidate binary'
            if ($selfTestBinary.Digest -cne ('sha256:' + ('0' * 64))) {
                throw 'candidate binary digest differs from the requested differential binding'
            }
        } catch { $binaryMismatchRejected = $true } finally {
            [Environment]::SetEnvironmentVariable(
                'TASTEGEO_DIFF_CANDIDATE_BINARY', $previousSelfTestBinary, 'Process')
            [Environment]::SetEnvironmentVariable(
                'TASTEGEO_DIFF_CANDIDATE_BINARY_SHA256', $previousSelfTestDigest, 'Process')
        }
        if (-not $binaryMismatchRejected -or (Test-Path -LiteralPath $binaryOutput)) {
            throw 'differential component self-test accepted a mismatched candidate binary'
        }
        Assert-HostCompatibleCandidateBinary ([Environment]::ProcessPath)
        $incompatibleBinary = Join-Path $root 'incompatible-candidate.bin'
        if ($IsWindows) {
            [IO.File]::WriteAllBytes($incompatibleBinary, [byte[]](0x7f, 0x45, 0x4c, 0x46, 0, 0, 0, 0))
        } else {
            [IO.File]::WriteAllBytes($incompatibleBinary, [byte[]](0x4d, 0x5a, 0, 0, 0, 0, 0, 0))
        }
        $incompatibleBinaryRejected = $false
        try {
            Assert-HostCompatibleCandidateBinary $incompatibleBinary
        } catch { $incompatibleBinaryRejected = $true }
        if (-not $incompatibleBinaryRejected) {
            throw 'differential component self-test accepted a foreign-host candidate binary'
        }
    } finally {
        if ([IO.Directory]::Exists($root)) { [IO.Directory]::Delete($root, $true) }
        if ($null -ne $nativeRoot -and [IO.Directory]::Exists($nativeRoot)) {
            [IO.Directory]::Delete($nativeRoot, $true)
        }
    }
    Write-Output 'DIFFERENTIAL_COMPONENT_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

$requiredArguments = @(
    $ExpectedSourceCommit, $EnvironmentIdentityManifestPath, $CandidateBinaryPath,
    $ExpectedCandidateBinaryDigest, $OutputDirectory
)
if (@($requiredArguments | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'differential component evidence arguments are incomplete'
}
if (($NativeBinaryProfile -and -not [string]::IsNullOrWhiteSpace($CandidateImageDigest)) -or
    (-not $NativeBinaryProfile -and [string]::IsNullOrWhiteSpace($CandidateImageDigest))) {
    throw 'differential component candidate identity mode is invalid'
}
$head = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
$status = (& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedSourceCommit -or
    -not [string]::IsNullOrWhiteSpace($status)) {
    throw 'differential release evidence requires the exact clean Rust source revision'
}
$output = [IO.Path]::GetFullPath($OutputDirectory)
$parent = Split-Path -Parent $output
if (-not (Test-Path -LiteralPath $parent -PathType Container) -or
    (Test-Path -LiteralPath $output)) {
    throw 'differential component output path is invalid'
}
$staging = Join-Path $parent ((Split-Path -Leaf $output) + ".staging-$PID")
if (Test-Path -LiteralPath $staging) { throw 'differential component staging already exists' }
$matrix = Get-RegularSnapshot (Join-Path $rust 'docs\differential-compatibility-matrix.json') `
    1MB 'differential matrix'
$knownPolicy = Get-RegularSnapshot (Join-Path $rust 'docs\known-differences-policy.json') `
    1MB 'known-differences policy'
$environmentIdentitySnapshot = Get-RegularSnapshot $EnvironmentIdentityManifestPath `
    1MB 'differential environment identity'
$environmentIdentityText = Get-Content -LiteralPath $environmentIdentitySnapshot.Path `
    -Raw -Encoding UTF8
$environmentIdentity = Assert-DifferentialEnvironmentIdentity `
    ($environmentIdentityText | ConvertFrom-Json -Depth 8) $environmentIdentityText `
    $ExpectedSourceCommit
$candidateBinary = Get-RegularSnapshot $CandidateBinaryPath 256MB 'candidate binary'
if ($candidateBinary.Digest -cne $ExpectedCandidateBinaryDigest) {
    throw 'candidate binary digest differs from the requested differential binding'
}
Assert-HostCompatibleCandidateBinary $candidateBinary.Path
$previousBinaryPath = [Environment]::GetEnvironmentVariable(
    'TASTEGEO_DIFF_CANDIDATE_BINARY', 'Process')
$previousBinaryDigest = [Environment]::GetEnvironmentVariable(
    'TASTEGEO_DIFF_CANDIDATE_BINARY_SHA256', 'Process')
try {
    [Environment]::SetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY', $candidateBinary.Path, 'Process')
    [Environment]::SetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY_SHA256', $candidateBinary.Digest, 'Process')
    $knownInvocationSucceeded = $true
    try {
        $knownOutput = (& (Join-Path $PSScriptRoot 'test-known-differences-policy.ps1') `
                -RequireReleaseEvidence 2>&1 | Out-String)
    } catch {
        $knownInvocationSucceeded = $false
        $knownOutput = $_ | Out-String
    }
    if (-not $knownInvocationSucceeded -or
        $knownOutput -notmatch 'KNOWN_DIFFERENCES_POLICY_GATE=PASS') {
        throw 'known-differences policy did not pass release validation'
    }
    $differentialInvocationSucceeded = $true
    try {
        $differentialOutput = (& (Join-Path $rust 'tools\test-differential-matrix.ps1') `
                -EnvFile $EnvFile -CandidateBinaryPath $candidateBinary.Path `
                -RequireReleaseEvidence 2>&1 | Out-String)
    } catch {
        $differentialInvocationSucceeded = $false
        $differentialOutput = $_ | Out-String
    }
    if (-not $differentialInvocationSucceeded -or
        $differentialOutput -notmatch '(?m)^DIFFERENTIAL_MATRIX_GATE=PASS\r?$') {
        throw 'complete live differential matrix did not pass'
    }
    $matrixDocument = Get-Content -LiteralPath $matrix.Path -Raw | ConvertFrom-Json -Depth 16
    $expectedCases = @($matrixDocument.cases | Sort-Object id)
    $matches = [regex]::Matches($differentialOutput,
        '(?m)^DIFFERENTIAL_CASE (DIFF-[0-9]{3}) PASS REQUESTS=([0-9]+)\r?$')
    if ($matches.Count -ne $expectedCases.Count -or
        (Get-MarkerInt $differentialOutput 'DIFFERENTIAL_AUTOMATED_PASS') -ne $expectedCases.Count -or
        (Get-MarkerInt $differentialOutput 'DIFFERENTIAL_PENDING') -ne 0) {
        throw 'differential execution cardinality is invalid'
    }
    $observed = @{}
    $totalRequests = 0
    foreach ($match in $matches) {
        $id = [string]$match.Groups[1].Value
        $requests = [int]$match.Groups[2].Value
        if ($observed.ContainsKey($id)) { throw 'differential execution contains a duplicate case' }
        $observed[$id] = $requests
        $totalRequests += $requests
    }
    foreach ($case in $expectedCases) {
        if (-not $observed.ContainsKey([string]$case.id) -or
            $observed[[string]$case.id] -ne [int]$case.request_count) {
            throw 'differential execution differs from the matrix contract'
        }
    }
    $executionText = (@($matches | ForEach-Object { $_.Value.TrimEnd("`r") }) -join "`n") + "`n"
    $executionBytes = [Text.Encoding]::UTF8.GetBytes($executionText)
    try {
        $executionDigest = 'sha256:' + [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($executionBytes)).ToLowerInvariant()
    } finally { [Array]::Clear($executionBytes, 0, $executionBytes.Length) }
    $cancellationObservation = [pscustomobject]@{
        reference = [pscustomobject]@{
            lock_wait_observed = [bool]::Parse((Get-MarkerText $differentialOutput `
                        'REFERENCE_BACKEND_LOCK_WAIT_OBSERVED' 'True|False'))
            disconnect_cancellation = [bool]::Parse((Get-MarkerText $differentialOutput `
                        'REFERENCE_BACKEND_DISCONNECT_CANCELLATION' 'True|False'))
            followup_recovered = [bool]::Parse((Get-MarkerText $differentialOutput `
                        'REFERENCE_BACKEND_FOLLOWUP_RECOVERED' 'True|False'))
            early_status = Get-MarkerText $differentialOutput `
                'REFERENCE_BACKEND_REQUEST_EARLY_STATUS' 'none|[1-5][0-9]{2}'
            early_failure = Get-MarkerText $differentialOutput `
                'REFERENCE_BACKEND_REQUEST_EARLY_FAILURE' 'none|timeout|cancelled|transport|other'
            early_category = Get-MarkerText $differentialOutput `
                'REFERENCE_BACKEND_REQUEST_EARLY_CATEGORY' '[A-Za-z0-9_.-]{1,80}'
        }
        candidate = [pscustomobject]@{
            lock_wait_observed = [bool]::Parse((Get-MarkerText $differentialOutput `
                        'CANDIDATE_BACKEND_LOCK_WAIT_OBSERVED' 'True|False'))
            disconnect_cancellation = [bool]::Parse((Get-MarkerText $differentialOutput `
                        'CANDIDATE_BACKEND_DISCONNECT_CANCELLATION' 'True|False'))
            followup_recovered = [bool]::Parse((Get-MarkerText $differentialOutput `
                        'CANDIDATE_BACKEND_FOLLOWUP_RECOVERED' 'True|False'))
            early_status = Get-MarkerText $differentialOutput `
                'CANDIDATE_BACKEND_REQUEST_EARLY_STATUS' 'none|[1-5][0-9]{2}'
            early_failure = Get-MarkerText $differentialOutput `
                'CANDIDATE_BACKEND_REQUEST_EARLY_FAILURE' 'none|timeout|cancelled|transport|other'
            early_category = Get-MarkerText $differentialOutput `
                'CANDIDATE_BACKEND_REQUEST_EARLY_CATEGORY' '[A-Za-z0-9_.-]{1,80}'
        }
    }
    Get-CancellationObservation $cancellationObservation | Out-Null
    $postgisOutput = (& (Join-Path $rust 'tools\test-postgis-reference-differential.ps1') `
            -EnvFile $EnvFile -CandidateBinaryPath $candidateBinary.Path `
            -RequireReleaseEvidence 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $postgisOutput -notmatch '(?m)^POSTGIS_REFERENCE_DIFFERENTIAL_GATE=PASS\r?$') {
        throw 'reference-backed PostGIS differential did not pass'
    }
    $featureCount = Get-MarkerInt $postgisOutput 'POSTGIS_REFERENCE_FEATURE_TYPE_COUNT'
    $statusExact = Get-MarkerInt $postgisOutput 'POSTGIS_REFERENCE_STATUS_EXACT'
    $contentExact = Get-MarkerInt $postgisOutput 'POSTGIS_REFERENCE_CONTENT_TYPE_EXACT'
    $matchedExact = Get-MarkerInt $postgisOutput 'POSTGIS_REFERENCE_MATCHED_EXACT'
    if ($featureCount -lt 1 -or $statusExact -ne $featureCount -or
        $contentExact -ne $featureCount -or $matchedExact -ne $featureCount) {
        throw 'reference-backed PostGIS differential cardinality is invalid'
    }
    $postgisMatches = [regex]::Matches($postgisOutput,
        '(?m)^POSTGIS_REFERENCE_RESULT INDEX=([0-9]{3}) STATUS_EXACT=(true|false) CONTENT_TYPE_EXACT=(true|false) MATCHED_EXACT=(true|false) REFERENCE_STATUS=([1-5][0-9]{2}) CANDIDATE_STATUS=([1-5][0-9]{2}) REFERENCE_MEDIA=([^\s]+) CANDIDATE_MEDIA=([^\s]+) REFERENCE_MATCHED=(unknown|[0-9]{1,20}) CANDIDATE_MATCHED=(unknown|[0-9]{1,20})\r?$')
    if ($postgisMatches.Count -ne $featureCount) {
        throw 'reference-backed PostGIS per-result evidence cardinality is invalid'
    }
    $postgisResults = @($postgisMatches | ForEach-Object {
            [pscustomobject]@{
                index = [int]$_.Groups[1].Value
                status_exact = [bool]::Parse($_.Groups[2].Value)
                content_type_exact = [bool]::Parse($_.Groups[3].Value)
                matched_exact = [bool]::Parse($_.Groups[4].Value)
                reference_status = [int]$_.Groups[5].Value
                candidate_status = [int]$_.Groups[6].Value
                reference_media = [string]$_.Groups[7].Value
                candidate_media = [string]$_.Groups[8].Value
                reference_matched = [string]$_.Groups[9].Value
                candidate_matched = [string]$_.Groups[10].Value
            }
        })
    Assert-SnapshotUnchanged $matrix 1MB 'differential matrix'
    Assert-SnapshotUnchanged $knownPolicy 1MB 'known-differences policy'
    Assert-SnapshotUnchanged $environmentIdentitySnapshot 1MB `
        'differential environment identity changed during differential component assembly'
    Assert-SnapshotUnchanged $candidateBinary 256MB 'candidate binary'
    $postStatus = (& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or -not [string]::IsNullOrWhiteSpace($postStatus)) {
        throw 'Rust source changed during differential execution'
    }
    $execution = [pscustomobject]@{
        case_count = $expectedCases.Count; request_count = $totalRequests
        case_ids = @($expectedCases | ForEach-Object { [string]$_.id })
        case_results = @($expectedCases | ForEach-Object {
                [pscustomobject]@{
                    id = [string]$_.id
                    request_count = [int]$observed[[string]$_.id]
                }
            })
        execution_digest = $executionDigest
    }
    $postgis = [pscustomobject]@{
        feature_type_count = $featureCount; status_exact = $statusExact
        content_type_exact = $contentExact; matched_exact = $matchedExact
        results = $postgisResults
    }
    $knownDocument = Get-Content -LiteralPath $knownPolicy.Path -Raw | ConvertFrom-Json -Depth 16
    $known = [pscustomobject]@{
        approved_count = @($knownDocument.approved).Count
        pending_count = @($knownDocument.pending).Count
        resolved_ids = @($knownDocument.resolved | ForEach-Object { [string]$_.id } | Sort-Object)
    }
    Write-OutputSet $staging $ExpectedSourceCommit $CandidateImageDigest `
        ([string]$environmentIdentity.reference_environment_digest) `
        ([string]$environmentIdentity.postgis_fixture_digest) `
        ([string]$environmentIdentity.runner_environment_digest) `
        $candidateBinary.Digest `
        $matrix.Digest $knownPolicy.Digest $execution $postgis $cancellationObservation $known `
        $matrixDocument $knownDocument $environmentIdentity
    Invoke-ComponentGate $staging
    Assert-DifferentialDetailBinding $staging $execution $postgis $cancellationObservation `
        $matrixDocument $knownDocument $environmentIdentity
    Move-Item -LiteralPath $staging -Destination $output
    Write-Output 'DIFFERENTIAL_COMPONENT_CHECK_COUNT=5'
    Write-Output 'DIFFERENTIAL_COMPONENT_EVIDENCE_GATE=PASS'
} catch {
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
    throw
} finally {
    [Environment]::SetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY', $previousBinaryPath, 'Process')
    [Environment]::SetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY_SHA256', $previousBinaryDigest, 'Process')
}
