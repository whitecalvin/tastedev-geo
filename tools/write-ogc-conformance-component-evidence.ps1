param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$CandidateImageDigest,
    [string]$ExternalEvidenceManifest,
    [string]$ExternalEvidenceRoot,
    [string]$RunnerVerifierBinaryPath,
    [string]$RunnerVerificationPolicyPath,
    [string]$RunnerTrustRootPath,
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$suitePolicyPath = Join-Path $rust 'docs\ogc-cite-suite-policy.json'
$suitePolicy = Get-Content -Raw -LiteralPath $suitePolicyPath | ConvertFrom-Json -Depth 16
$suitePolicyDigest = 'sha256:' + (
    Get-FileHash -LiteralPath $suitePolicyPath -Algorithm SHA256).Hash.ToLowerInvariant()
$suitePolicyByReport = @{}
foreach ($report in @($suitePolicy.reports)) {
    $suitePolicyByReport[[string]$report.report_id] = $report
}
$requiredChecks = @('ows-common', 'wms', 'wfs', 'wmts', 'wcs')
$caseMap = [ordered]@{
    'ows-common' = [ordered]@{ internal = @('OWS-001'); external = $null }
    'wms' = [ordered]@{ internal = @('WMS-001', 'WMS-002', 'WMS-003', 'WMS-004'); external = 'CITE-001' }
    'wfs' = [ordered]@{ internal = @('WFS-001', 'WFS-002', 'WFS-003'); external = 'CITE-002' }
    'wmts' = [ordered]@{ internal = @('WMTS-001'); external = 'CITE-003' }
    'wcs' = [ordered]@{ internal = @('WCS-001'); external = 'CITE-004' }
}

function Get-RegularSnapshot {
    param([string]$Path, [long]$MaximumBytes, [string]$Label)
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or
        $item.Length -gt $MaximumBytes) { throw "$Label is not a bounded regular file" }
    [pscustomobject]@{
        Path = $item.FullName
        Bytes = [long]$item.Length
        Sha256 = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-SnapshotUnchanged {
    param($Snapshot, [long]$MaximumBytes, [string]$Label)
    $current = Get-RegularSnapshot $Snapshot.Path $MaximumBytes $Label
    if ($current.Bytes -ne $Snapshot.Bytes -or $current.Sha256 -cne $Snapshot.Sha256) {
        throw "$Label changed during component assembly"
    }
}

function Assert-UniqueJsonKeys {
    param([System.Text.Json.JsonElement]$Element, [int]$Depth = 0)
    if ($Depth -gt 32) { throw 'OGC component manifest JSON depth exceeds policy' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) { throw 'OGC component manifest contains a duplicate key' }
            Assert-UniqueJsonKeys $property.Value ($Depth + 1)
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        foreach ($item in $Element.EnumerateArray()) { Assert-UniqueJsonKeys $item ($Depth + 1) }
    }
}

function Read-StrictJsonSnapshot($Snapshot) {
    $bytes = [IO.File]::ReadAllBytes($Snapshot.Path)
    $digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    if ($bytes.Length -ne $Snapshot.Bytes -or $digest -cne $Snapshot.Sha256) {
        [Array]::Clear($bytes, 0, $bytes.Length)
        throw 'OGC component manifest changed before parsing'
    }
    $memory = [IO.MemoryStream]::new($bytes, $false)
    $document = $null
    try {
        $options = [System.Text.Json.JsonDocumentOptions]::new()
        $options.MaxDepth = 32
        $document = [System.Text.Json.JsonDocument]::Parse($memory, $options)
        Assert-UniqueJsonKeys $document.RootElement
        $text = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
        return $text | ConvertFrom-Json -Depth 32
    } catch {
        throw 'OGC component manifest is not strict JSON'
    } finally {
        if ($null -ne $document) { $document.Dispose() }
        $memory.Dispose()
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Write-CanonicalJson {
    param($Value, [string]$Path)
    $json = ($Value | ConvertTo-Json -Depth 16).Replace("`r`n", "`n") + "`n"
    [IO.File]::WriteAllText($Path, $json, [Text.UTF8Encoding]::new($false))
}

function Write-OutputSet {
    param(
        [string]$Directory,
        [string]$SourceCommit,
        [string]$ImageDigest,
        [string]$MatrixDigest,
        [string]$ManifestDigest,
        $Manifest,
        $Matrix,
        $RunnerStatement,
        [string]$RunnerSignatureBase64
    )
    if (Test-Path -LiteralPath $Directory) { throw 'OGC component output directory already exists' }
    [IO.Directory]::CreateDirectory($Directory) | Out-Null
    $artifacts = Join-Path $Directory 'artifacts'
    [IO.Directory]::CreateDirectory($artifacts) | Out-Null
    $reportsByCase = @{}
    foreach ($report in @($Manifest.reports)) {
        $caseId = [string]$report.case_id
        if ($reportsByCase.ContainsKey($caseId)) {
            $reportsByCase[$caseId] = @($reportsByCase[$caseId]) + $report
        } else {
            $reportsByCase[$caseId] = @($report)
        }
    }
    $matrixByCase = @{}
    foreach ($case in @($Matrix.cases)) { $matrixByCase[[string]$case.id] = $case }
    $checks = @()
    foreach ($checkId in $requiredChecks) {
        $mapping = $caseMap[$checkId]
        $payload = [ordered]@{
            schema_version = 1
            check_id = $checkId
            decision = 'pass'
            source_revision = $SourceCommit
            candidate_image_digest = $ImageDigest
            matrix_sha256 = $MatrixDigest
            matrix_schema_version = [uint16]$Matrix.schema_version
            matrix_profile = [string]$Matrix.profile
            matrix_release_evidence = [bool]$Matrix.release_evidence
            internal_cases = @($mapping.internal)
            internal_case_records = @($mapping.internal | ForEach-Object {
                    $record = $matrixByCase[$_]
                    if ($null -eq $record) { throw 'OGC component internal case mapping is incomplete' }
                    $record
                })
            internal_decision = 'pass'
        }
        if ($null -ne $mapping.external) {
            $external = @($reportsByCase[$mapping.external] | Sort-Object report_id)
            if ($external.Count -eq 0) { throw 'OGC component external case mapping is incomplete' }
            $payload.external_case = [string]$mapping.external
            $payload.external_decision = 'pass'
            $payload.external_report_count = [uint16]$external.Count
            $payload.suite_policy_sha256 = [string]$Manifest.suite_policy_sha256
            $payload.teamengine_version = [string]$Manifest.teamengine_version
            $payload.teamengine_commit = [string]$Manifest.teamengine_commit
            $payload.runner_environment_digest = [string]$Manifest.runner_environment_digest
            $payload.external_manifest_sha256 = $ManifestDigest
            $payload.external_reports = $external
            $payload.runner_attestation = $Manifest.runner_attestation
            $payload.runner_execution_statement = $RunnerStatement
            $payload.runner_signature_base64 = $RunnerSignatureBase64
        }
        $relative = "$checkId.json"
        $path = Join-Path $artifacts $relative
        Write-CanonicalJson $payload $path
        $checks += [ordered]@{
            id = $checkId
            decision = 'pass'
            evidence_digest = 'sha256:' + (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
            relative_path = $relative
        }
    }
    Write-CanonicalJson ([ordered]@{
            schema_version = 1
            component_id = 'ogc-conformance'
            source_revision = $SourceCommit
            candidate_image_digest = $ImageDigest
            checks = $checks
        }) (Join-Path $Directory 'ogc-conformance-input.json')
}

function Invoke-ComponentGate([string]$Directory) {
    $input = Join-Path $Directory 'ogc-conformance-input.json'
    $artifacts = Join-Path $Directory 'artifacts'
    $report = Join-Path $Directory 'ogc-conformance-report.json'
    $output = (& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') -p compat-tests `
            --bin component-evidence-gate -- --input $input `
            --policy (Join-Path $rust 'docs\release-component-policy.json') `
            --artifact-root $artifacts --output $report 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $report -PathType Leaf)) {
        throw 'OGC conformance component evidence gate failed'
    }
    $document = Get-Content -LiteralPath $report -Raw | ConvertFrom-Json -Depth 16
    if ([string]$document.component_id -cne 'ogc-conformance' -or
        [string]$document.decision -cne 'pass' -or [int]$document.check_count -ne 5) {
        throw 'OGC conformance component report is invalid'
    }
}

function Assert-ConformanceDetailBinding {
    param(
        [string]$Directory,
        $Manifest,
        $Matrix,
        $RunnerStatement,
        [string]$RunnerSignatureBase64
    )
    $matrixByCase = @{}
    foreach ($case in @($Matrix.cases)) { $matrixByCase[[string]$case.id] = $case }
    $reportsByCase = @{}
    foreach ($report in @($Manifest.reports)) {
        $caseId = [string]$report.case_id
        if ($reportsByCase.ContainsKey($caseId)) {
            $reportsByCase[$caseId] = @($reportsByCase[$caseId]) + $report
        } else {
            $reportsByCase[$caseId] = @($report)
        }
    }
    foreach ($checkId in $requiredChecks) {
        $mapping = $caseMap[$checkId]
        $artifact = Get-Content -Raw -LiteralPath (Join-Path $Directory "artifacts\$checkId.json") |
            ConvertFrom-Json -Depth 20
        $expectedInternal = @($mapping.internal | ForEach-Object { $matrixByCase[$_] }) |
            ConvertTo-Json -Depth 20 -Compress
        $actualInternal = @($artifact.internal_case_records) | ConvertTo-Json -Depth 20 -Compress
        if ([uint16]$artifact.matrix_schema_version -ne [uint16]$Matrix.schema_version -or
            [string]$artifact.matrix_profile -cne [string]$Matrix.profile -or
            [bool]$artifact.matrix_release_evidence -ne [bool]$Matrix.release_evidence -or
            $actualInternal -cne $expectedInternal) {
            throw 'OGC component conformance-detail binding differs from accepted inputs'
        }
        if ($null -ne $mapping.external) {
            $expectedExternal = @($reportsByCase[$mapping.external] | Sort-Object report_id) |
                ConvertTo-Json -Depth 20 -Compress
            $actualExternal = @($artifact.external_reports) | ConvertTo-Json -Depth 20 -Compress
            $expectedAttestation = $Manifest.runner_attestation | ConvertTo-Json -Depth 20 -Compress
            $actualAttestation = $artifact.runner_attestation | ConvertTo-Json -Depth 20 -Compress
            $expectedStatement = $RunnerStatement | ConvertTo-Json -Depth 20 -Compress
            $actualStatement = $artifact.runner_execution_statement | ConvertTo-Json -Depth 20 -Compress
            if ($actualExternal -cne $expectedExternal -or
                [int]$artifact.external_report_count -ne @($reportsByCase[$mapping.external]).Count -or
                [string]$artifact.suite_policy_sha256 -cne [string]$Manifest.suite_policy_sha256 -or
                [string]$artifact.teamengine_version -cne [string]$Manifest.teamengine_version -or
                [string]$artifact.teamengine_commit -cne [string]$Manifest.teamengine_commit -or
                [string]$artifact.runner_environment_digest -cne
                    [string]$Manifest.runner_environment_digest -or
                $actualAttestation -cne $expectedAttestation -or
                $actualStatement -cne $expectedStatement -or
                [string]$artifact.runner_signature_base64 -cne $RunnerSignatureBase64) {
                throw "OGC component conformance-detail binding differs from accepted inputs: $checkId"
            }
        }
    }
}

if ($SelfTest) {
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) ("tastegeo-ogc-component-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    try {
        $reports = @()
        $definitions = @(
            @('CITE-001-WMS11', 'CITE-001', 'WMS', '1.1.1', 'ets-wms11'),
            @('CITE-001-WMS13', 'CITE-001', 'WMS', '1.3.0', 'ets-wms13'),
            @('CITE-002-WFS10', 'CITE-002', 'WFS', '1.0.0', 'ets-wfs10'),
            @('CITE-002-WFS11', 'CITE-002', 'WFS', '1.1.0', 'ets-wfs11'),
            @('CITE-002-WFS20', 'CITE-002', 'WFS', '2.0.0', 'ets-wfs20'),
            @('CITE-003-WMTS10', 'CITE-003', 'WMTS', '1.0.0', 'ets-wmts10'),
            @('CITE-004-WCS10', 'CITE-004', 'WCS', '1.0.0', 'ets-wcs10')
        )
        for ($index = 0; $index -lt $definitions.Count; $index++) {
            $suitePin = $suitePolicyByReport[[string]$definitions[$index][0]]
            if ($null -eq $suitePin) { throw 'OGC component self-test suite policy is incomplete' }
            $reports += [pscustomobject]@{
                report_id = $definitions[$index][0]; case_id = $definitions[$index][1]
                service = $definitions[$index][2]; version = $definitions[$index][3]
                suite_id = $definitions[$index][4]
                suite_version = [string]$suitePin.suite_version
                suite_commit = [string]$suitePin.suite_commit; format = 'earl-rdfxml'
                path = "$($definitions[$index][0]).rdf"
                sha256 = ([string]($index + 1)) * 64; bytes = 128
            }
        }
        $runnerStatement = [pscustomobject]@{
            schema_version = 2; source_commit = 'a' * 40
            candidate_image_digest = 'sha256:' + ('b' * 64)
            suite_policy_sha256 = $suitePolicyDigest
            teamengine_version = [string]$suitePolicy.teamengine.version
            teamengine_commit = [string]$suitePolicy.teamengine.commit
            runner_environment_digest = 'sha256:' + ('d' * 64)
            runner_identity_digest = 'sha256:' + ('6' * 64); reports = $reports
        }
        $manifest = [pscustomobject]@{
            schema_version = 3; source_commit = 'a' * 40
            candidate_image_digest = 'sha256:' + ('b' * 64)
            suite_policy_sha256 = $suitePolicyDigest
            teamengine_version = [string]$suitePolicy.teamengine.version
            teamengine_commit = [string]$suitePolicy.teamengine.commit
            runner_environment_digest = 'sha256:' + ('d' * 64)
            runner_attestation = [pscustomobject]@{
                statement_path = 'execution-statement.json'; statement_sha256 = '1' * 64
                statement_bytes = 128; signature_path = 'execution-statement.sig'
                signature_sha256 = '2' * 64; signature_bytes = 32
                signature_verification = 'verified'; runner_identity_digest = 'sha256:' + ('6' * 64)
                verifier_digest = 'sha256:' + ('7' * 64); trust_root_digest = 'sha256:' + ('8' * 64)
            }
            reports = $reports
        }
        $matrix = Get-Content -Raw -LiteralPath (Join-Path $rust 'docs\ogc-conformance-matrix.json') |
            ConvertFrom-Json -Depth 20
        Write-OutputSet $temporaryRoot ('a' * 40) ('sha256:' + ('b' * 64)) `
            ('sha256:' + ('c' * 64)) ('sha256:' + ('e' * 64)) $manifest $matrix `
            $runnerStatement 'c2VsZi10ZXN0LXNpZ25hdHVyZQ=='
        Invoke-ComponentGate $temporaryRoot
        Assert-ConformanceDetailBinding $temporaryRoot $manifest $matrix $runnerStatement `
            'c2VsZi10ZXN0LXNpZ25hdHVyZQ=='
        $signatureInputOutput = (& (Join-Path $PSScriptRoot 'verify-sigstore-component.ps1') `
                -SelfTest -SelfTestEvidencePath `
                (Join-Path $temporaryRoot 'ogc-conformance-report.json') 2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or
            $signatureInputOutput -notmatch 'EXTERNAL_COMPONENT_SIGNATURE_INPUT_SELF_TEST=PASS' -or
            $signatureInputOutput -notmatch 'COMPONENT_SIGNATURE_RESULT_SELF_TEST=PASS') {
            throw 'OGC component report is incompatible with the independent signature verifier'
        }
        if (@(Get-ChildItem -LiteralPath (Join-Path $temporaryRoot 'artifacts') -File).Count -ne 5) {
            throw 'OGC component self-test artifact cardinality is invalid'
        }
        $wmsArtifactPath = Join-Path $temporaryRoot 'artifacts\wms.json'
        $wmsArtifact = Get-Content -Raw -LiteralPath $wmsArtifactPath |
            ConvertFrom-Json -Depth 20
        $wmsArtifact.runner_execution_statement.reports[0].suite_id = 'suite-relabelled'
        Write-CanonicalJson $wmsArtifact $wmsArtifactPath
        $attestationDriftRejected = $false
        try {
            Assert-ConformanceDetailBinding $temporaryRoot $manifest $matrix $runnerStatement `
                'c2VsZi10ZXN0LXNpZ25hdHVyZQ=='
        } catch { $attestationDriftRejected = $true }
        if (-not $attestationDriftRejected) {
            throw 'OGC component self-test accepted runner statement drift'
        }
        $overwriteRejected = $false
        try {
            Write-OutputSet $temporaryRoot ('a' * 40) ('sha256:' + ('b' * 64)) `
                ('sha256:' + ('c' * 64)) ('sha256:' + ('e' * 64)) $manifest $matrix
        } catch { $overwriteRejected = $true }
        if (-not $overwriteRejected) { throw 'OGC component self-test accepted output overwrite' }
    } finally {
        if (Test-Path -LiteralPath $temporaryRoot) { [IO.Directory]::Delete($temporaryRoot, $true) }
    }
    Write-Output 'OGC_CONFORMANCE_COMPONENT_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

$requiredArguments = @(
    $ExpectedSourceCommit, $CandidateImageDigest, $ExternalEvidenceManifest,
    $ExternalEvidenceRoot, $RunnerVerifierBinaryPath, $RunnerVerificationPolicyPath,
    $RunnerTrustRootPath, $OutputDirectory
)
if (@($requiredArguments | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'OGC conformance component evidence arguments are incomplete'
}
$head = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
$status = (& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedSourceCommit -or
    -not [string]::IsNullOrWhiteSpace($status)) {
    throw 'OGC release evidence requires the exact clean Rust source revision'
}
$output = [IO.Path]::GetFullPath($OutputDirectory)
$parent = Split-Path -Parent $output
if (-not (Test-Path -LiteralPath $parent -PathType Container) -or
    (Test-Path -LiteralPath $output)) {
    throw 'OGC conformance component output path is invalid'
}
$staging = Join-Path $parent ((Split-Path -Leaf $output) + ".staging-$PID")
if (Test-Path -LiteralPath $staging) { throw 'OGC conformance component staging already exists' }

$manifestSnapshot = Get-RegularSnapshot $ExternalEvidenceManifest 1MB 'OGC CITE manifest'
$matrixSnapshot = Get-RegularSnapshot (Join-Path $rust 'docs\ogc-conformance-matrix.json') 1MB 'OGC conformance matrix'
$manifest = Read-StrictJsonSnapshot $manifestSnapshot
$matrix = Read-StrictJsonSnapshot $matrixSnapshot
$evidenceRoot = [IO.Path]::GetFullPath($ExternalEvidenceRoot).TrimEnd(
    [IO.Path]::DirectorySeparatorChar)
$evidencePrefix = $evidenceRoot + [IO.Path]::DirectorySeparatorChar
$statementPath = [IO.Path]::GetFullPath((Join-Path $evidenceRoot (
            [string]$manifest.runner_attestation.statement_path).Replace(
            '/', [IO.Path]::DirectorySeparatorChar)))
$signaturePath = [IO.Path]::GetFullPath((Join-Path $evidenceRoot (
            [string]$manifest.runner_attestation.signature_path).Replace(
            '/', [IO.Path]::DirectorySeparatorChar)))
if (-not $statementPath.StartsWith($evidencePrefix, [StringComparison]::OrdinalIgnoreCase) -or
    -not $signaturePath.StartsWith($evidencePrefix, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'OGC runner attestation escapes the evidence root'
}
$statementSnapshot = Get-RegularSnapshot $statementPath 1MB 'OGC runner execution statement'
$signatureSnapshot = Get-RegularSnapshot $signaturePath 1MB 'OGC runner signature'
if ($statementSnapshot.Bytes -ne [uint64]$manifest.runner_attestation.statement_bytes -or
    $statementSnapshot.Sha256 -cne [string]$manifest.runner_attestation.statement_sha256 -or
    $signatureSnapshot.Bytes -ne [uint64]$manifest.runner_attestation.signature_bytes -or
    $signatureSnapshot.Sha256 -cne [string]$manifest.runner_attestation.signature_sha256) {
    throw 'OGC runner attestation differs from the manifest'
}
$runnerStatement = Read-StrictJsonSnapshot $statementSnapshot
$signatureBytes = [IO.File]::ReadAllBytes($signatureSnapshot.Path)
try {
    $signatureDigest = [Convert]::ToHexString(
        [Security.Cryptography.SHA256]::HashData($signatureBytes)).ToLowerInvariant()
    if ($signatureBytes.Length -ne $signatureSnapshot.Bytes -or
        $signatureDigest -cne $signatureSnapshot.Sha256) {
        throw 'OGC runner signature changed before component assembly'
    }
    $runnerSignatureBase64 = [Convert]::ToBase64String($signatureBytes)
} finally {
    [Array]::Clear($signatureBytes, 0, $signatureBytes.Length)
}
try {
    $matrixOutput = (& (Join-Path $PSScriptRoot 'test-ogc-conformance-matrix.ps1') `
            -RequireReleaseEvidence -ExternalEvidenceManifest $manifestSnapshot.Path `
            -ExternalEvidenceRoot $ExternalEvidenceRoot -ExpectedSourceCommit $ExpectedSourceCommit `
            -ExpectedImageDigest $CandidateImageDigest `
            -RunnerVerifierBinaryPath $RunnerVerifierBinaryPath `
            -RunnerVerificationPolicyPath $RunnerVerificationPolicyPath `
            -RunnerTrustRootPath $RunnerTrustRootPath 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or $matrixOutput -notmatch 'OGC_AUTOMATED_PASS=10' -or
        $matrixOutput -notmatch 'OGC_EXTERNAL_PASS=4' -or
        $matrixOutput -notmatch 'OGC_CONFORMANCE_GATE=PASS') {
        throw 'complete OGC conformance matrix did not pass'
    }
    Assert-SnapshotUnchanged $manifestSnapshot 1MB 'OGC CITE manifest'
    Assert-SnapshotUnchanged $matrixSnapshot 1MB 'OGC conformance matrix'
    Assert-SnapshotUnchanged $statementSnapshot 1MB 'OGC runner execution statement'
    Assert-SnapshotUnchanged $signatureSnapshot 1MB 'OGC runner signature'
    foreach ($report in @($manifest.reports)) {
        $relative = ([string]$report.path).Replace('/', [IO.Path]::DirectorySeparatorChar)
        $path = Join-Path ([IO.Path]::GetFullPath($ExternalEvidenceRoot)) $relative
        $snapshot = Get-RegularSnapshot $path 32MB 'OGC CITE report'
        if ($snapshot.Bytes -ne [uint64]$report.bytes -or
            $snapshot.Sha256 -cne [string]$report.sha256) {
            throw 'OGC CITE report changed after conformance validation'
        }
    }
    Write-OutputSet $staging $ExpectedSourceCommit $CandidateImageDigest `
        ('sha256:' + $matrixSnapshot.Sha256) ('sha256:' + $manifestSnapshot.Sha256) `
        $manifest $matrix $runnerStatement $runnerSignatureBase64
    Invoke-ComponentGate $staging
    Assert-ConformanceDetailBinding $staging $manifest $matrix $runnerStatement $runnerSignatureBase64
    Assert-SnapshotUnchanged $statementSnapshot 1MB 'OGC runner execution statement'
    Assert-SnapshotUnchanged $signatureSnapshot 1MB 'OGC runner signature'
    Move-Item -LiteralPath $staging -Destination $output
    Write-Output 'OGC_CONFORMANCE_COMPONENT_CHECK_COUNT=5'
    Write-Output 'OGC_CONFORMANCE_COMPONENT_EVIDENCE_GATE=PASS'
} catch {
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
    throw
}
