param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$CandidateImageDigest,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ReferenceEnvironmentDigest,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$PostgisFixtureDigest,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$RunnerEnvironmentDigest,
    [string]$CandidateBinaryPath,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedCandidateBinaryDigest,
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$project = Split-Path -Parent $rust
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
        $KnownDifferences,
        $MatrixDocument,
        $KnownDocument
    )
    $authenticated = Get-AuthenticatedContract $MatrixDocument $Execution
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
            feature_type_count = [int]$Postgis.feature_type_count
            status_exact = [int]$Postgis.status_exact
            content_type_exact = [int]$Postgis.content_type_exact
            matched_exact = [int]$Postgis.matched_exact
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
    Write-CanonicalJson ([ordered]@{
            schema_version = 1; component_id = 'differential-compatibility'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest; checks = $checks
        }) (Join-Path $Directory 'differential-compatibility-input.json')
}

function Invoke-ComponentGate([string]$Directory) {
    $report = Join-Path $Directory 'differential-compatibility-report.json'
    $output = (& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') `
            -p compat-tests --bin component-evidence-gate -- `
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
    param([string]$Directory, $Execution, $MatrixDocument, $KnownDocument)
    $authenticated = Get-AuthenticatedContract $MatrixDocument $Execution
    $sameIdentity = Get-Content -Raw -LiteralPath `
        (Join-Path $Directory 'artifacts\same-identity.json') | ConvertFrom-Json -Depth 20
    $core = Get-Content -Raw -LiteralPath (Join-Path $Directory 'artifacts\core-services.json') |
        ConvertFrom-Json -Depth 20
    $cancellation = Get-Content -Raw -LiteralPath `
        (Join-Path $Directory 'artifacts\cancellation-timeout.json') | ConvertFrom-Json -Depth 20
    $known = Get-Content -Raw -LiteralPath `
        (Join-Path $Directory 'artifacts\known-differences.json') | ConvertFrom-Json -Depth 20
    $expectedCases = @($MatrixDocument.cases | Sort-Object id) | ConvertTo-Json -Depth 20 -Compress
    $actualCases = @($core.matrix_cases) | ConvertTo-Json -Depth 20 -Compress
    $expectedExecution = @($Execution.case_results | Sort-Object id) |
        ConvertTo-Json -Depth 20 -Compress
    $actualExecution = @($core.execution_cases) | ConvertTo-Json -Depth 20 -Compress
    $expectedCancellation = @($MatrixDocument.cases | Where-Object id -eq 'DIFF-016')[0] |
        ConvertTo-Json -Depth 20 -Compress
    $actualCancellation = $cancellation.case_contract | ConvertTo-Json -Depth 20 -Compress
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
    if ($actualCases -cne $expectedCases -or $actualExecution -cne $expectedExecution -or
        $actualIdentity -cne $expectedIdentity -or
        $actualIdentityExecution -cne $expectedIdentityExecution -or
        [int]$sameIdentity.structural_comparison_count -ne
            [int]$authenticated.Case.structural_comparison_count -or
        $actualCancellation -cne $expectedCancellation -or $actualKnown -cne $expectedKnown) {
        throw 'differential component case-detail binding differs from accepted inputs'
    }
}

function Get-MarkerInt([string]$Text, [string]$Name) {
    $match = [regex]::Match($Text, "(?m)^$([regex]::Escape($Name))=([0-9]+)\r?$")
    if (-not $match.Success) { throw 'required differential result marker is missing' }
    [int]$match.Groups[1].Value
}

if ($SelfTest) {
    $root = Join-Path ([IO.Path]::GetTempPath()) `
        ("tastegeo-differential-component-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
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
        }
        $known = [pscustomobject]@{
            approved_count = 0; pending_count = 0; resolved_ids = @('DIFF-009', 'DIFF-016')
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
                ('sha256:' + ('1' * 64)) ('sha256:' + ('2' * 64)) $execution $postgis $known `
                $invalidMatrix $knownDocument
        } catch { $invalidDetailsRejected = $true }
        if (-not $invalidDetailsRejected -or (Test-Path -LiteralPath $invalidRoot)) {
            throw 'differential component self-test accepted invalid authenticated request details'
        }
        Write-OutputSet $root ('a' * 40) ('sha256:' + ('b' * 64)) `
            ('sha256:' + ('c' * 64)) ('sha256:' + ('d' * 64)) ('sha256:' + ('e' * 64)) `
            ('sha256:' + ('0' * 64)) `
            ('sha256:' + ('1' * 64)) ('sha256:' + ('2' * 64)) $execution $postgis $known `
            $matrixDocument $knownDocument
        Invoke-ComponentGate $root
        Assert-DifferentialDetailBinding $root $execution $matrixDocument $knownDocument
        $verification = (& (Join-Path $PSScriptRoot 'verify-sigstore-component.ps1') -SelfTest `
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
        $overwriteRejected = $false
        try {
            Write-OutputSet $root ('a' * 40) ('sha256:' + ('b' * 64)) `
                ('sha256:' + ('c' * 64)) ('sha256:' + ('d' * 64)) ('sha256:' + ('e' * 64)) `
                ('sha256:' + ('0' * 64)) `
                ('sha256:' + ('1' * 64)) ('sha256:' + ('2' * 64)) $execution $postgis $known `
                $matrixDocument $knownDocument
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
            & (Join-Path $project 'tools\capture-candidate.ps1') -OutputRoot $binaryOutput *> $null
        } catch { $binaryMismatchRejected = $true } finally {
            [Environment]::SetEnvironmentVariable(
                'TASTEGEO_DIFF_CANDIDATE_BINARY', $previousSelfTestBinary, 'Process')
            [Environment]::SetEnvironmentVariable(
                'TASTEGEO_DIFF_CANDIDATE_BINARY_SHA256', $previousSelfTestDigest, 'Process')
        }
        if (-not $binaryMismatchRejected -or (Test-Path -LiteralPath $binaryOutput)) {
            throw 'differential component self-test accepted a mismatched candidate binary'
        }
    } finally {
        if ([IO.Directory]::Exists($root)) { [IO.Directory]::Delete($root, $true) }
    }
    Write-Output 'DIFFERENTIAL_COMPONENT_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

$requiredArguments = @(
    $ExpectedSourceCommit, $CandidateImageDigest, $ReferenceEnvironmentDigest,
    $PostgisFixtureDigest, $RunnerEnvironmentDigest, $CandidateBinaryPath,
    $ExpectedCandidateBinaryDigest, $OutputDirectory
)
if (@($requiredArguments | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'differential component evidence arguments are incomplete'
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
$candidateBinary = Get-RegularSnapshot $CandidateBinaryPath 256MB 'candidate binary'
if ($candidateBinary.Digest -cne $ExpectedCandidateBinaryDigest) {
    throw 'candidate binary digest differs from the requested differential binding'
}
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
        $differentialOutput = (& (Join-Path $project 'tools\test-differential-matrix.ps1') `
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
    $postgisOutput = (& (Join-Path $project 'tools\test-postgis-reference-differential.ps1') `
            2>&1 | Out-String)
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
    Assert-SnapshotUnchanged $matrix 1MB 'differential matrix'
    Assert-SnapshotUnchanged $knownPolicy 1MB 'known-differences policy'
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
    }
    $knownDocument = Get-Content -LiteralPath $knownPolicy.Path -Raw | ConvertFrom-Json -Depth 16
    $known = [pscustomobject]@{
        approved_count = @($knownDocument.approved).Count
        pending_count = @($knownDocument.pending).Count
        resolved_ids = @($knownDocument.resolved | ForEach-Object { [string]$_.id } | Sort-Object)
    }
    Write-OutputSet $staging $ExpectedSourceCommit $CandidateImageDigest `
        $ReferenceEnvironmentDigest $PostgisFixtureDigest $RunnerEnvironmentDigest `
        $candidateBinary.Digest `
        $matrix.Digest $knownPolicy.Digest $execution $postgis $known `
        $matrixDocument $knownDocument
    Invoke-ComponentGate $staging
    Assert-DifferentialDetailBinding $staging $execution $matrixDocument $knownDocument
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
