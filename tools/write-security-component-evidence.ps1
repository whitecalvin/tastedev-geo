param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$CandidateImageDigest,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$RunnerEnvironmentDigest,
    [string]$HostedFuzzEvidenceDirectory,
    [string]$HostedFuzzAttestationDirectory,
    [string]$ProductionDistributedReportPath,
    [string]$NativeFfiAuditReportPath,
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$requiredChecks = @(
    'attack-matrix', 'hosted-fuzz', 'vulnerability-scan', 'native-ffi-audit',
    'distributed-controls'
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
        throw "$Label changed during security component assembly"
    }
}

function Get-DirectorySnapshot([string]$Path, [long]$MaximumFileBytes, [string]$Label) {
    $root = [IO.Path]::GetFullPath($Path)
    if (-not (Test-Path -LiteralPath $root -PathType Container)) { throw "$Label is missing" }
    $rootItem = Get-Item -LiteralPath $root -Force
    if ($null -ne $rootItem.LinkType) { throw "$Label root is a link" }
    $files = @(Get-ChildItem -LiteralPath $root -Recurse -File -Force | Sort-Object FullName)
    if ($files.Count -eq 0) { throw "$Label is empty" }
    $records = @()
    foreach ($file in $files) {
        if ($null -ne $file.LinkType -or $file.Length -le 0 -or $file.Length -gt $MaximumFileBytes) {
            throw "$Label contains an invalid file"
        }
        $relative = [IO.Path]::GetRelativePath($root, $file.FullName).Replace('\', '/')
        if ($relative.StartsWith('../', [StringComparison]::Ordinal) -or
            [IO.Path]::IsPathRooted($relative)) { throw "$Label contains an escaped path" }
        $records += [pscustomobject]@{
            Relative = $relative; Bytes = [long]$file.Length
            Digest = 'sha256:' + (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    }
    $body = (@($records | ForEach-Object {
                '{0}`t{1}`t{2}' -f $_.Relative, $_.Bytes, $_.Digest
            }) -join "`n") + "`n"
    $bytes = [Text.Encoding]::UTF8.GetBytes($body)
    try {
        $digest = 'sha256:' + [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    } finally { [Array]::Clear($bytes, 0, $bytes.Length) }
    [pscustomobject]@{ Path = $root; Files = $records; Digest = $digest }
}

function Assert-DirectorySnapshotUnchanged($Snapshot, [long]$MaximumFileBytes, [string]$Label) {
    $current = Get-DirectorySnapshot $Snapshot.Path $MaximumFileBytes $Label
    if ($current.Digest -cne $Snapshot.Digest -or
        $current.Files.Count -ne $Snapshot.Files.Count) {
        throw "$Label changed during security component assembly"
    }
}

function Write-CanonicalJson($Value, [string]$Path) {
    $json = (($Value | ConvertTo-Json -Depth 20) -replace "`r", '') + "`n"
    [IO.File]::WriteAllText($Path, $json, [Text.UTF8Encoding]::new($false))
}

function Write-OutputSet {
    param(
        [string]$Directory,
        [string]$SourceCommit,
        [string]$ImageDigest,
        [string]$RunnerDigest,
        [string]$MatrixDigest,
        [string]$ExecutionDigest,
        [string[]]$AutomatedCaseIds,
        [string]$FuzzEvidenceDigest,
        [string]$FuzzAttestationDigest,
        [string]$DistributedReportDigest,
        [string]$NativeReportDigest,
        $MatrixDocument,
        $FuzzEvidenceFiles,
        $FuzzAttestationFiles,
        $DistributedReport,
        $NativeReport
    )
    if (Test-Path -LiteralPath $Directory) { throw 'security component output directory already exists' }
    [IO.Directory]::CreateDirectory($Directory) | Out-Null
    $artifacts = Join-Path $Directory 'artifacts'
    [IO.Directory]::CreateDirectory($artifacts) | Out-Null
    $supplyCases = @($AutomatedCaseIds | Where-Object { $_ -like 'SUPPLY-*' })
    $payloads = [ordered]@{
        'attack-matrix' = [ordered]@{
            schema_version = 1; check_id = 'attack-matrix'; decision = 'pass'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            runner_environment_digest = $RunnerDigest; matrix_digest = $MatrixDigest
            execution_digest = $ExecutionDigest; automated_case_count = $AutomatedCaseIds.Count
            automated_case_ids = @($AutomatedCaseIds); external_case_ids = @('FUZZ-002', 'DIST-001', 'FFI-001')
            matrix_schema_version = [uint16]$MatrixDocument.schema_version
            matrix_release_evidence = [bool]$MatrixDocument.release_evidence
            matrix_cases = @($MatrixDocument.cases | Sort-Object id)
        }
        'hosted-fuzz' = [ordered]@{
            schema_version = 1; check_id = 'hosted-fuzz'; decision = 'pass'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            runner_environment_digest = $RunnerDigest; case_id = 'FUZZ-002'
            evidence_tree_digest = $FuzzEvidenceDigest
            attestation_tree_digest = $FuzzAttestationDigest; target_count = 3
            evidence_files = @($FuzzEvidenceFiles | Sort-Object Relative)
            attestation_files = @($FuzzAttestationFiles | Sort-Object Relative)
        }
        'vulnerability-scan' = [ordered]@{
            schema_version = 1; check_id = 'vulnerability-scan'; decision = 'pass'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            runner_environment_digest = $RunnerDigest; matrix_digest = $MatrixDigest
            execution_digest = $ExecutionDigest; supply_chain_case_ids = $supplyCases
            cargo_deny_case_id = 'SUPPLY-001'
            supply_chain_cases = @($MatrixDocument.cases |
                Where-Object id -like 'SUPPLY-*' | Sort-Object id)
        }
        'native-ffi-audit' = [ordered]@{
            schema_version = 1; check_id = 'native-ffi-audit'; decision = 'pass'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            case_id = 'FFI-001'; report_digest = $NativeReportDigest
            audit_report = $NativeReport
        }
        'distributed-controls' = [ordered]@{
            schema_version = 1; check_id = 'distributed-controls'; decision = 'pass'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            case_id = 'DIST-001'; report_digest = $DistributedReportDigest
            distributed_report = $DistributedReport
        }
    }
    $checks = @()
    foreach ($checkId in $requiredChecks) {
        $relative = "$checkId.json"
        $path = Join-Path $artifacts $relative
        Write-CanonicalJson $payloads[$checkId] $path
        $checks += [ordered]@{
            id = $checkId; decision = 'pass'
            evidence_digest = 'sha256:' + (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
            relative_path = $relative
        }
    }
    Write-CanonicalJson ([ordered]@{
            schema_version = 1; component_id = 'security'; source_revision = $SourceCommit
            candidate_image_digest = $ImageDigest; checks = $checks
        }) (Join-Path $Directory 'security-input.json')
}

function Invoke-ComponentGate([string]$Directory) {
    $report = Join-Path $Directory 'security-report.json'
    $output = (& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') `
            -p tastegeo-compat-tests --bin component-evidence-gate -- `
            --input (Join-Path $Directory 'security-input.json') `
            --policy (Join-Path $rust 'docs\release-component-policy.json') `
            --artifact-root (Join-Path $Directory 'artifacts') --output $report 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $report -PathType Leaf)) {
        throw 'security component evidence gate failed'
    }
    $document = Get-Content -LiteralPath $report -Raw | ConvertFrom-Json -Depth 16
    if ([string]$document.component_id -cne 'security' -or
        [string]$document.decision -cne 'pass' -or [int]$document.check_count -ne 5) {
        throw 'security component report is invalid'
    }
}

function Assert-SecurityDetailBinding {
    param(
        [string]$Directory,
        $MatrixDocument,
        $FuzzEvidenceFiles,
        $FuzzAttestationFiles,
        $DistributedReport,
        $NativeReport
    )
    $attack = Get-Content -Raw -LiteralPath (Join-Path $Directory 'artifacts\attack-matrix.json') |
        ConvertFrom-Json -Depth 24
    $fuzz = Get-Content -Raw -LiteralPath (Join-Path $Directory 'artifacts\hosted-fuzz.json') |
        ConvertFrom-Json -Depth 24
    $vulnerability = Get-Content -Raw -LiteralPath `
        (Join-Path $Directory 'artifacts\vulnerability-scan.json') | ConvertFrom-Json -Depth 24
    $native = Get-Content -Raw -LiteralPath `
        (Join-Path $Directory 'artifacts\native-ffi-audit.json') | ConvertFrom-Json -Depth 24
    $distributed = Get-Content -Raw -LiteralPath `
        (Join-Path $Directory 'artifacts\distributed-controls.json') | ConvertFrom-Json -Depth 24
    $expectedCases = @($MatrixDocument.cases | Sort-Object id) | ConvertTo-Json -Depth 24 -Compress
    $actualCases = @($attack.matrix_cases) | ConvertTo-Json -Depth 24 -Compress
    $expectedSupply = @($MatrixDocument.cases | Where-Object id -like 'SUPPLY-*' | Sort-Object id) |
        ConvertTo-Json -Depth 24 -Compress
    $actualSupply = @($vulnerability.supply_chain_cases) | ConvertTo-Json -Depth 24 -Compress
    $expectedFuzz = @($FuzzEvidenceFiles, $FuzzAttestationFiles) | ConvertTo-Json -Depth 24 -Compress
    $actualFuzz = @($fuzz.evidence_files, $fuzz.attestation_files) | ConvertTo-Json -Depth 24 -Compress
    if ($actualCases -cne $expectedCases -or $actualSupply -cne $expectedSupply -or
        $actualFuzz -cne $expectedFuzz -or
        ($native.audit_report | ConvertTo-Json -Depth 24 -Compress) -cne
            ($NativeReport | ConvertTo-Json -Depth 24 -Compress) -or
        ($distributed.distributed_report | ConvertTo-Json -Depth 24 -Compress) -cne
            ($DistributedReport | ConvertTo-Json -Depth 24 -Compress)) {
        throw 'security component evidence-detail binding differs from accepted inputs'
    }
}

if ($SelfTest) {
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) (
        "tastegeo-security-component-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    try {
        $source = 'a' * 40
        $image = 'sha256:' + ('b' * 64)
        $matrixDocument = Get-Content -Raw -LiteralPath `
            (Join-Path $rust 'docs\security-attack-matrix.json') | ConvertFrom-Json -Depth 24
        $caseIds = @($matrixDocument.cases | Where-Object status -eq 'automated' |
            ForEach-Object { [string]$_.id })
        $fuzzEvidenceFiles = @([pscustomobject]@{
                Relative = 'fuzz-result.json'; Bytes = 1; Digest = 'sha256:' + ('4' * 64)
            })
        $fuzzAttestationFiles = @([pscustomobject]@{
                Relative = 'fuzz-attestation.json'; Bytes = 1; Digest = 'sha256:' + ('5' * 64)
            })
        $distributedReport = [pscustomobject]@{ schema_version = 2; decision = 'pass'; node_count = 2 }
        $nativeReport = [pscustomobject]@{ schema_version = 2; decision = 'pass'; scope_count = 4 }
        Write-OutputSet $temporaryRoot $source $image ('sha256:' + ('c' * 64)) `
            ('sha256:' + ('d' * 64)) ('sha256:' + ('e' * 64)) $caseIds `
            ('sha256:' + ('f' * 64)) ('sha256:' + ('1' * 64)) `
            ('sha256:' + ('2' * 64)) ('sha256:' + ('3' * 64)) $matrixDocument `
            $fuzzEvidenceFiles $fuzzAttestationFiles $distributedReport $nativeReport
        Invoke-ComponentGate $temporaryRoot
        Assert-SecurityDetailBinding $temporaryRoot $matrixDocument $fuzzEvidenceFiles `
            $fuzzAttestationFiles $distributedReport $nativeReport
        $signatureOutput = (& (Join-Path $PSScriptRoot 'verify-ssh-component-signature.ps1') `
                -SelfTest -SelfTestEvidencePath (Join-Path $temporaryRoot 'security-report.json') `
                -SelfTestComponentId security 2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or
            $signatureOutput -notmatch 'EXTERNAL_COMPONENT_SIGNATURE_INPUT_SELF_TEST=PASS' -or
            $signatureOutput -notmatch 'COMPONENT_SIGNATURE_RESULT_SELF_TEST=PASS') {
            throw 'security component report is incompatible with the independent signature verifier'
        }
        $inputPath = Join-Path $temporaryRoot 'security-input.json'
        $inputDocument = Get-Content -LiteralPath $inputPath -Raw | ConvertFrom-Json -Depth 16
        $inputDocument.checks = @($inputDocument.checks | Where-Object id -ne 'distributed-controls')
        Write-CanonicalJson $inputDocument $inputPath
        $missingOutput = (& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') `
                -p tastegeo-compat-tests --bin component-evidence-gate -- --input $inputPath `
                --policy (Join-Path $rust 'docs\release-component-policy.json') `
                --artifact-root (Join-Path $temporaryRoot 'artifacts') 2>&1 | Out-String)
        if ($LASTEXITCODE -eq 0) { throw 'security component self-test accepted a missing check' }
        $overwriteRejected = $false
        try {
            Write-OutputSet $temporaryRoot $source $image ('sha256:' + ('c' * 64)) `
                ('sha256:' + ('d' * 64)) ('sha256:' + ('e' * 64)) $caseIds `
                ('sha256:' + ('f' * 64)) ('sha256:' + ('1' * 64)) `
                ('sha256:' + ('2' * 64)) ('sha256:' + ('3' * 64)) $matrixDocument `
                $fuzzEvidenceFiles $fuzzAttestationFiles $distributedReport $nativeReport
        } catch { $overwriteRejected = $true }
        if (-not $overwriteRejected) { throw 'security component self-test accepted output overwrite' }
    } finally {
        if (Test-Path -LiteralPath $temporaryRoot) { [IO.Directory]::Delete($temporaryRoot, $true) }
    }
    Write-Output 'SECURITY_COMPONENT_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

$required = @(
    $ExpectedSourceCommit, $CandidateImageDigest, $RunnerEnvironmentDigest,
    $HostedFuzzEvidenceDirectory, $HostedFuzzAttestationDirectory,
    $ProductionDistributedReportPath, $NativeFfiAuditReportPath, $OutputDirectory
)
if (@($required | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'security component evidence arguments are incomplete'
}
$head = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
$status = (& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedSourceCommit -or
    -not [string]::IsNullOrWhiteSpace($status)) {
    throw 'security release evidence requires the exact clean Rust source revision'
}
$output = [IO.Path]::GetFullPath($OutputDirectory)
$parent = Split-Path -Parent $output
if (-not (Test-Path -LiteralPath $parent -PathType Container) -or
    (Test-Path -LiteralPath $output)) { throw 'security component output path is invalid' }
$staging = Join-Path $parent ((Split-Path -Leaf $output) + ".staging-$PID")
if (Test-Path -LiteralPath $staging) { throw 'security component staging already exists' }

$matrix = Get-RegularSnapshot (Join-Path $rust 'docs\security-attack-matrix.json') 1MB 'security matrix'
$distributed = Get-RegularSnapshot $ProductionDistributedReportPath 2MB 'production distributed report'
$native = Get-RegularSnapshot $NativeFfiAuditReportPath 2MB 'native FFI audit report'
$fuzzEvidence = Get-DirectorySnapshot $HostedFuzzEvidenceDirectory 1MB 'hosted fuzz evidence'
$fuzzAttestation = Get-DirectorySnapshot $HostedFuzzAttestationDirectory 8MB 'hosted fuzz attestation'
try {
    $matrixOutput = (& (Join-Path $PSScriptRoot 'test-security-matrix.ps1') `
            -HostedFuzzEvidenceDirectory $fuzzEvidence.Path `
            -HostedFuzzAttestationDirectory $fuzzAttestation.Path `
            -ExpectedSourceCommit $ExpectedSourceCommit `
            -ExpectedCandidateImageDigest $CandidateImageDigest `
            -ProductionDistributedReportPath $distributed.Path `
            -NativeFfiAuditReportPath $native.Path -RequireReleaseEvidence 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or $matrixOutput -notmatch '(?m)^SECURITY_MATRIX_GATE=PASS\r?$' -or
        $matrixOutput -notmatch '(?m)^SECURITY_AUTOMATED_PASS=80\r?$' -or
        $matrixOutput -notmatch '(?m)^SECURITY_EXTERNAL_PASS=3\r?$' -or
        $matrixOutput -notmatch '(?m)^SECURITY_PENDING=0\r?$') {
        throw 'complete security matrix did not pass'
    }
    $manifest = Get-Content -LiteralPath $matrix.Path -Raw | ConvertFrom-Json -Depth 16
    $expectedCases = @($manifest.cases | Sort-Object id)
    $matches = [regex]::Matches($matrixOutput, '(?m)^SECURITY_CASE ([A-Z]+-[0-9]{3}) PASS\r?$')
    if ($matches.Count -ne $expectedCases.Count) { throw 'security execution cardinality is invalid' }
    $observed = @{}
    foreach ($match in $matches) {
        $id = [string]$match.Groups[1].Value
        if ($observed.ContainsKey($id)) { throw 'security execution contains a duplicate case' }
        $observed[$id] = $true
    }
    foreach ($case in $expectedCases) {
        if (-not $observed.ContainsKey([string]$case.id)) {
            throw 'security execution differs from the attack matrix'
        }
    }
    $executionText = (@($matches | ForEach-Object { $_.Value.TrimEnd("`r") }) -join "`n") + "`n"
    $executionBytes = [Text.Encoding]::UTF8.GetBytes($executionText)
    try {
        $executionDigest = 'sha256:' + [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($executionBytes)).ToLowerInvariant()
    } finally { [Array]::Clear($executionBytes, 0, $executionBytes.Length) }
    Assert-SnapshotUnchanged $matrix 1MB 'security matrix'
    Assert-SnapshotUnchanged $distributed 2MB 'production distributed report'
    Assert-SnapshotUnchanged $native 2MB 'native FFI audit report'
    Assert-DirectorySnapshotUnchanged $fuzzEvidence 1MB 'hosted fuzz evidence'
    Assert-DirectorySnapshotUnchanged $fuzzAttestation 8MB 'hosted fuzz attestation'
    $postStatus = (& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or -not [string]::IsNullOrWhiteSpace($postStatus)) {
        throw 'Rust source changed during security execution'
    }
    $automatedIds = @($expectedCases | Where-Object status -eq 'automated' |
        ForEach-Object { [string]$_.id })
    $distributedDocument = Get-Content -Raw -LiteralPath $distributed.Path | ConvertFrom-Json -Depth 24
    $nativeDocument = Get-Content -Raw -LiteralPath $native.Path | ConvertFrom-Json -Depth 24
    Write-OutputSet $staging $ExpectedSourceCommit $CandidateImageDigest $RunnerEnvironmentDigest `
        $matrix.Digest $executionDigest $automatedIds $fuzzEvidence.Digest `
        $fuzzAttestation.Digest $distributed.Digest $native.Digest $manifest `
        $fuzzEvidence.Files $fuzzAttestation.Files $distributedDocument $nativeDocument
    Invoke-ComponentGate $staging
    Assert-SecurityDetailBinding $staging $manifest $fuzzEvidence.Files `
        $fuzzAttestation.Files $distributedDocument $nativeDocument
    Move-Item -LiteralPath $staging -Destination $output
    Write-Output 'SECURITY_COMPONENT_CHECK_COUNT=5'
    Write-Output 'SECURITY_COMPONENT_EVIDENCE_GATE=PASS'
} catch {
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
    throw
}
