param(
    [ValidatePattern('^[0-9a-f]{40}$')][string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')][string]$CandidateImageDigest,
    [string]$ProductionDistributedInputPath,
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$rustRoot = Split-Path -Parent $PSScriptRoot
$requiredChecks = @('node-independence', 'identity-edge', 'shared-state', 'failure-partition', 'automatic-rollback')

function Get-BoundedSnapshot {
    param([string]$Path)
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or $item.Length -gt 1MB) {
        throw 'distributed input/report is not a bounded regular file'
    }
    [pscustomobject]@{
        Path = $item.FullName
        Bytes = [long]$item.Length
        Digest = 'sha256:' + (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-Unchanged {
    param($Snapshot)
    $current = Get-BoundedSnapshot -Path $Snapshot.Path
    if ($current.Bytes -ne $Snapshot.Bytes -or $current.Digest -cne $Snapshot.Digest) {
        throw 'distributed evidence changed during assembly'
    }
}

function Write-CanonicalJson {
    param($Value, [string]$Path)
    $body = (($Value | ConvertTo-Json -Depth 24) -replace "`r", '') + "`n"
    [IO.File]::WriteAllText($Path, $body, [Text.UTF8Encoding]::new($false))
}

function Invoke-DistributedGate {
    param([string]$InputPath, [string]$OutputPath)
    $null = & cargo run --quiet --manifest-path (Join-Path $rustRoot 'Cargo.toml') `
        -p tastegeo-compat-tests --bin production-distributed-gate -- `
        --input $InputPath --output $OutputPath 2>&1
    $exitCode = $LASTEXITCODE
    $outputExists = Test-Path -LiteralPath $OutputPath -PathType Leaf
    if ($exitCode -ne 0 -or -not $outputExists) {
        throw "production distributed evidence did not pass (exit=$exitCode, output=$outputExists)"
    }
    Get-Content -Raw -LiteralPath $OutputPath | ConvertFrom-Json -Depth 16
}

function Assert-PassingReport {
    param($Report, [string]$Source, [string]$Image)
    $expectedProperties = @(
        'schema_version', 'decision', 'reason', 'source_revision', 'candidate_image_digest',
        'deployment_manifest_digest', 'identity_policy_digest', 'edge_policy_digest',
        'previous_image_digest', 'node_count', 'failure_domain_count', 'safe_read_count',
        'identity_check_count', 'edge_limit_check_count', 'shared_state_operation_count'
    ) | Sort-Object
    $actualProperties = @($Report.PSObject.Properties.Name | Sort-Object)
    if (@(Compare-Object $actualProperties $expectedProperties -SyncWindow 0).Count -ne 0 -or
        [int]$Report.schema_version -ne 2 -or
        [string]$Report.decision -cne 'pass' -or
        [string]$Report.reason -cne 'production-distributed-gate-passed' -or
        [string]$Report.source_revision -cne $Source -or
        [string]$Report.candidate_image_digest -cne $Image) {
        throw 'production distributed PASS report is invalid'
    }
    foreach ($field in @('candidate_image_digest', 'deployment_manifest_digest', 'identity_policy_digest', 'edge_policy_digest', 'previous_image_digest')) {
        if ([string]$Report.$field -cnotmatch '^sha256:[0-9a-f]{64}$') {
            throw 'production distributed digest is invalid'
        }
    }
    if ([string]$Report.previous_image_digest -ceq $Image -or
        [uint64]$Report.node_count -lt 2 -or
        [uint64]$Report.failure_domain_count -lt 2 -or
        [uint64]$Report.safe_read_count -eq 0 -or
        [uint64]$Report.identity_check_count -eq 0 -or
        [uint64]$Report.edge_limit_check_count -eq 0 -or
        [uint64]$Report.shared_state_operation_count -eq 0) {
        throw 'production distributed cardinality is invalid'
    }
}

function New-ComponentInput {
    param(
        [string]$Directory,
        [string]$Source,
        [string]$Image,
        [string]$InputDigest,
        [string]$ReportDigest,
        $Report,
        $TypedInput
    )
    if (Test-Path -LiteralPath $Directory) {
        throw 'distributed component output exists'
    }
    [IO.Directory]::CreateDirectory($Directory) | Out-Null
    $artifacts = Join-Path $Directory 'artifacts'
    [IO.Directory]::CreateDirectory($artifacts) | Out-Null
    $common = [ordered]@{
        schema_version = 1
        decision = 'pass'
        source_revision = $Source
        candidate_image_digest = $Image
        previous_image_digest = [string]$Report.previous_image_digest
        deployment_manifest_digest = [string]$Report.deployment_manifest_digest
        identity_policy_digest = [string]$Report.identity_policy_digest
        edge_policy_digest = [string]$Report.edge_policy_digest
        input_digest = $InputDigest
        report_digest = $ReportDigest
    }
    if ([int]$TypedInput.schema_version -ne 2 -or
        [string]$TypedInput.evidence.source_revision -cne $Source -or
        [string]$TypedInput.evidence.candidate_image_digest -cne $Image) {
        throw 'distributed typed input identity is invalid'
    }
    $nodeIdentityEdge = @($TypedInput.evidence.nodes | ForEach-Object {
        [ordered]@{
            node_id = [string]$_.node_id
            authorized_identity_check_count = [uint64]$_.authorized_identity_check_count
            authorized_identity_error_count = [uint64]$_.authorized_identity_error_count
            unauthorized_identity_check_count = [uint64]$_.unauthorized_identity_check_count
            unauthorized_identity_bypass_count = [uint64]$_.unauthorized_identity_bypass_count
            edge_limit_check_count = [uint64]$_.edge_limit_check_count
            edge_limit_bypass_count = [uint64]$_.edge_limit_bypass_count
        }
    })
    $nodeSafeReads = @($TypedInput.evidence.nodes | ForEach-Object {
        [ordered]@{
            node_id = [string]$_.node_id
            safe_read_count = [uint64]$_.safe_read_count
            safe_read_error_count = [uint64]$_.safe_read_error_count
        }
    })
    $specific = @{
        'node-independence' = [ordered]@{
            minimum_node_count = [uint64]$TypedInput.policy.minimum_node_count
            minimum_failure_domain_count = [uint64]$TypedInput.policy.minimum_failure_domain_count
            node_count = [uint64]$Report.node_count
            failure_domain_count = [uint64]$Report.failure_domain_count
            nodes = @($TypedInput.evidence.nodes)
        }
        'identity-edge' = [ordered]@{
            minimum_identity_checks_per_node = [uint64]$TypedInput.policy.minimum_identity_checks_per_node
            minimum_edge_limit_checks_per_node = [uint64]$TypedInput.policy.minimum_edge_limit_checks_per_node
            maximum_control_recovery_milliseconds = [uint64]$TypedInput.policy.maximum_control_recovery_milliseconds
            identity_check_count = [uint64]$Report.identity_check_count
            edge_limit_check_count = [uint64]$Report.edge_limit_check_count
            identity_revocation = [string]$TypedInput.evidence.identity_revocation
            identity_revocation_milliseconds = [uint64]$TypedInput.evidence.identity_revocation_milliseconds
            node_identity_edge_observations = $nodeIdentityEdge
        }
        'shared-state' = [ordered]@{
            minimum_shared_state_operations = [uint64]$TypedInput.policy.minimum_shared_state_operations
            shared_state_operation_count = [uint64]$Report.shared_state_operation_count
            shared_state = $TypedInput.evidence.shared_state
        }
        'failure-partition' = [ordered]@{
            minimum_safe_reads_per_node = [uint64]$TypedInput.policy.minimum_safe_reads_per_node
            maximum_control_recovery_milliseconds = [uint64]$TypedInput.policy.maximum_control_recovery_milliseconds
            safe_read_count = [uint64]$Report.safe_read_count
            node_safe_read_observations = $nodeSafeReads
            node_failure = $TypedInput.evidence.node_failure
            network_partition = $TypedInput.evidence.network_partition
        }
        'automatic-rollback' = [ordered]@{
            maximum_rollback_milliseconds = [uint64]$TypedInput.policy.maximum_rollback_milliseconds
            expected_previous_image_digest = [string]$TypedInput.policy.expected_previous_image_digest
            rollback = $TypedInput.evidence.rollback
        }
    }
    $checks = @()
    foreach ($id in $requiredChecks) {
        $artifact = [ordered]@{}
        foreach ($entry in $common.GetEnumerator()) { $artifact[$entry.Key] = $entry.Value }
        $artifact.check_id = $id
        foreach ($entry in $specific[$id].GetEnumerator()) { $artifact[$entry.Key] = $entry.Value }
        $relativePath = "$id.json"
        $artifactPath = Join-Path $artifacts $relativePath
        Write-CanonicalJson -Value $artifact -Path $artifactPath
        $checks += [ordered]@{
            id = $id
            decision = 'pass'
            evidence_digest = 'sha256:' + (Get-FileHash -LiteralPath $artifactPath -Algorithm SHA256).Hash.ToLowerInvariant()
            relative_path = $relativePath
        }
    }
    Write-CanonicalJson -Value ([ordered]@{
        schema_version = 1
        component_id = 'distributed-runtime'
        source_revision = $Source
        candidate_image_digest = $Image
        checks = $checks
    }) -Path (Join-Path $Directory 'distributed-runtime-input.json')
}

function Invoke-ComponentGate {
    param([string]$Directory)
    $reportPath = Join-Path $Directory 'distributed-runtime-report.json'
    $null = & cargo run --quiet --manifest-path (Join-Path $rustRoot 'Cargo.toml') `
        -p tastegeo-compat-tests --bin component-evidence-gate -- `
        --input (Join-Path $Directory 'distributed-runtime-input.json') `
        --policy (Join-Path $rustRoot 'docs\release-component-policy.json') `
        --artifact-root (Join-Path $Directory 'artifacts') --output $reportPath 2>&1
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $reportPath -PathType Leaf)) {
        throw 'distributed component gate failed'
    }
    $report = Get-Content -Raw -LiteralPath $reportPath | ConvertFrom-Json -Depth 16
    if ([string]$report.component_id -cne 'distributed-runtime' -or
        [string]$report.decision -cne 'pass' -or [int]$report.check_count -ne 5) {
        throw 'distributed component report is invalid'
    }
}

function Assert-ControlDetailBinding {
    param([string]$Directory, $TypedInput)
    $artifacts = Join-Path $Directory 'artifacts'
    $node = Get-Content -Raw -LiteralPath (Join-Path $artifacts 'node-independence.json') | ConvertFrom-Json -Depth 24
    $identity = Get-Content -Raw -LiteralPath (Join-Path $artifacts 'identity-edge.json') | ConvertFrom-Json -Depth 24
    $shared = Get-Content -Raw -LiteralPath (Join-Path $artifacts 'shared-state.json') | ConvertFrom-Json -Depth 24
    $failure = Get-Content -Raw -LiteralPath (Join-Path $artifacts 'failure-partition.json') | ConvertFrom-Json -Depth 24
    $rollback = Get-Content -Raw -LiteralPath (Join-Path $artifacts 'automatic-rollback.json') | ConvertFrom-Json -Depth 24
    if (@($node.nodes).Count -lt 2 -or $null -eq $node.minimum_node_count -or
        $null -eq $node.minimum_failure_domain_count -or
        @($identity.node_identity_edge_observations).Count -lt 2 -or
        $null -eq $identity.identity_revocation -or
        $null -eq $identity.identity_revocation_milliseconds -or
        $null -eq $shared.shared_state -or
        $null -eq $failure.node_failure -or $null -eq $failure.network_partition -or
        $null -eq $failure.maximum_control_recovery_milliseconds -or
        $null -eq $rollback.rollback -or $null -eq $rollback.maximum_rollback_milliseconds -or
        $null -eq $rollback.expected_previous_image_digest) {
        throw 'distributed component omits control-detail binding'
    }
    $actualNodes = @($node.nodes) | ConvertTo-Json -Depth 16 -Compress
    $expectedNodes = @($TypedInput.evidence.nodes) | ConvertTo-Json -Depth 16 -Compress
    $actualShared = $shared.shared_state | ConvertTo-Json -Depth 16 -Compress
    $expectedShared = $TypedInput.evidence.shared_state | ConvertTo-Json -Depth 16 -Compress
    $actualFailure = @($failure.node_failure, $failure.network_partition) | ConvertTo-Json -Depth 16 -Compress
    $expectedFailure = @($TypedInput.evidence.node_failure, $TypedInput.evidence.network_partition) | ConvertTo-Json -Depth 16 -Compress
    $actualRollback = $rollback.rollback | ConvertTo-Json -Depth 16 -Compress
    $expectedRollback = $TypedInput.evidence.rollback | ConvertTo-Json -Depth 16 -Compress
    if ($actualNodes -cne $expectedNodes -or $actualShared -cne $expectedShared -or
        $actualFailure -cne $expectedFailure -or $actualRollback -cne $expectedRollback -or
        [uint64]$node.minimum_node_count -ne [uint64]$TypedInput.policy.minimum_node_count -or
        [uint64]$node.minimum_failure_domain_count -ne [uint64]$TypedInput.policy.minimum_failure_domain_count -or
        [string]$identity.identity_revocation -cne [string]$TypedInput.evidence.identity_revocation -or
        [uint64]$identity.identity_revocation_milliseconds -ne [uint64]$TypedInput.evidence.identity_revocation_milliseconds -or
        [uint64]$failure.maximum_control_recovery_milliseconds -ne [uint64]$TypedInput.policy.maximum_control_recovery_milliseconds -or
        [uint64]$rollback.maximum_rollback_milliseconds -ne [uint64]$TypedInput.policy.maximum_rollback_milliseconds -or
        [string]$rollback.expected_previous_image_digest -cne [string]$TypedInput.policy.expected_previous_image_digest) {
        throw 'distributed component control-detail binding differs from typed input'
    }
}

function New-PassingInput {
    param([string]$Path, [string]$Source, [string]$Image)
    $document = Get-Content -Raw -LiteralPath (Join-Path $rustRoot 'docs\production-distributed-input.template.json') | ConvertFrom-Json -Depth 24
    $document.evidence.source_revision = $Source
    $document.evidence.candidate_image_digest = $Image
    foreach ($node in $document.evidence.nodes) {
        $node.safe_read_count = 4
        $node.authorized_identity_check_count = 2
        $node.unauthorized_identity_check_count = 2
        $node.edge_limit_check_count = 10
    }
    $document.evidence.identity_revocation = 'preserved'
    $document.evidence.identity_revocation_milliseconds = 1
    $document.evidence.shared_state.observation = 'observed'
    $document.evidence.shared_state.operation_count = 10
    $document.evidence.shared_state.cache_consistency_preserved = $true
    $document.evidence.shared_state.lock_exclusion_preserved = $true
    $document.evidence.shared_state.audit_consistency_preserved = $true
    foreach ($recovery in @($document.evidence.node_failure, $document.evidence.network_partition)) {
        $recovery.outcome = 'recovered'
        $recovery.recovery_milliseconds = 1
        $recovery.readiness = 'preserved'
        $recovery.state_integrity = 'preserved'
    }
    $document.evidence.rollback.activation = 'automatic'
    $document.evidence.rollback.recovery_milliseconds = 1
    $document.evidence.rollback.readiness = 'preserved'
    $document.evidence.rollback.state_integrity = 'preserved'
    Write-CanonicalJson -Value $document -Path $Path
}

if ($SelfTest) {
    $root = Join-Path ([IO.Path]::GetTempPath()) ("tastegeo-distributed-component-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($root) | Out-Null
    try {
        $source = 'a' * 40
        $image = 'sha256:' + ('b' * 64)
        $inputPath = Join-Path $root 'input.json'
        $typedReportPath = Join-Path $root 'typed-report.json'
        New-PassingInput -Path $inputPath -Source $source -Image $image
        $report = Invoke-DistributedGate -InputPath $inputPath -OutputPath $typedReportPath
        Assert-PassingReport -Report $report -Source $source -Image $image
        $typedInput = Get-Content -Raw -LiteralPath $inputPath | ConvertFrom-Json -Depth 24
        $inputDigest = (Get-BoundedSnapshot -Path $inputPath).Digest
        $reportDigest = (Get-BoundedSnapshot -Path $typedReportPath).Digest
        $component = Join-Path $root 'component'
        New-ComponentInput -Directory $component -Source $source -Image $image `
            -InputDigest $inputDigest -ReportDigest $reportDigest -Report $report `
            -TypedInput $typedInput
        Invoke-ComponentGate -Directory $component
        Assert-ControlDetailBinding -Directory $component -TypedInput $typedInput
        $overwriteRejected = $false
        try {
            New-ComponentInput -Directory $component -Source $source -Image $image `
                -InputDigest $inputDigest -ReportDigest $reportDigest -Report $report `
                -TypedInput $typedInput
        } catch { $overwriteRejected = $true }
        if (-not $overwriteRejected) { throw 'distributed component overwrote existing output' }
        $signature = & (Join-Path $PSScriptRoot 'verify-ssh-component-signature.ps1') `
            -SelfTest -SelfTestEvidencePath (Join-Path $component 'distributed-runtime-report.json') `
            -SelfTestComponentId 'distributed-runtime' 2>&1 | Out-String
        if ($LASTEXITCODE -ne 0 -or $signature -notmatch 'EXTERNAL_COMPONENT_SIGNATURE_INPUT_SELF_TEST=PASS') {
            throw 'distributed component is incompatible with independent verification'
        }
        $weak = Get-Content -Raw -LiteralPath (Join-Path $component 'distributed-runtime-input.json') | ConvertFrom-Json -Depth 16
        $weak.checks = @($weak.checks | Where-Object id -ne 'automatic-rollback')
        Write-CanonicalJson -Value $weak -Path (Join-Path $component 'distributed-runtime-input.json')
        $null = & cargo run --quiet --manifest-path (Join-Path $rustRoot 'Cargo.toml') `
            -p tastegeo-compat-tests --bin component-evidence-gate -- `
            --input (Join-Path $component 'distributed-runtime-input.json') `
            --policy (Join-Path $rustRoot 'docs\release-component-policy.json') `
            --artifact-root (Join-Path $component 'artifacts') 2>&1
        if ($LASTEXITCODE -eq 0) { throw 'distributed component accepted missing check' }
    }
    finally {
        if (Test-Path -LiteralPath $root) { [IO.Directory]::Delete($root, $true) }
    }
    Write-Output 'DISTRIBUTED_RUNTIME_COMPONENT_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

$requiredArguments = @($ExpectedSourceCommit, $CandidateImageDigest, $ProductionDistributedInputPath, $OutputDirectory)
if (@($requiredArguments | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'distributed component arguments are incomplete'
}
$head = (& git -C $rustRoot rev-parse HEAD 2>$null | Out-String).Trim()
$status = (& git -C $rustRoot status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedSourceCommit -or -not [string]::IsNullOrWhiteSpace($status)) {
    throw 'distributed evidence requires exact clean Rust source'
}
$inputSnapshot = Get-BoundedSnapshot -Path $ProductionDistributedInputPath
$output = [IO.Path]::GetFullPath($OutputDirectory)
$parent = Split-Path -Parent $output
if (-not (Test-Path -LiteralPath $parent -PathType Container) -or (Test-Path -LiteralPath $output)) {
    throw 'distributed component output path is invalid'
}
$staging = Join-Path $parent ((Split-Path -Leaf $output) + ".staging-$PID")
$component = Join-Path $parent ((Split-Path -Leaf $output) + ".component-$PID")
if ((Test-Path -LiteralPath $staging) -or (Test-Path -LiteralPath $component)) {
    throw 'distributed component staging exists'
}
$createdStaging = $false
$createdComponent = $false
try {
    [IO.Directory]::CreateDirectory($staging) | Out-Null
    $createdStaging = $true
    $typedReportPath = Join-Path $staging 'production-distributed-report.json'
    $report = Invoke-DistributedGate -InputPath $inputSnapshot.Path -OutputPath $typedReportPath
    Assert-PassingReport -Report $report -Source $ExpectedSourceCommit -Image $CandidateImageDigest
    $typedInput = Get-Content -Raw -LiteralPath $inputSnapshot.Path | ConvertFrom-Json -Depth 24
    $reportSnapshot = Get-BoundedSnapshot -Path $typedReportPath
    Assert-Unchanged -Snapshot $inputSnapshot
    New-ComponentInput -Directory $component -Source $ExpectedSourceCommit -Image $CandidateImageDigest `
        -InputDigest $inputSnapshot.Digest -ReportDigest $reportSnapshot.Digest -Report $report `
        -TypedInput $typedInput
    $createdComponent = $true
    Invoke-ComponentGate -Directory $component
    Assert-ControlDetailBinding -Directory $component -TypedInput $typedInput
    Assert-Unchanged -Snapshot $inputSnapshot
    Assert-Unchanged -Snapshot $reportSnapshot
    $postStatus = (& git -C $rustRoot status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
    if (-not [string]::IsNullOrWhiteSpace($postStatus)) { throw 'Rust source changed during distributed assembly' }
    Move-Item -LiteralPath $typedReportPath -Destination (Join-Path $component 'production-distributed-report.json')
    [IO.Directory]::Delete($staging, $true)
    $createdStaging = $false
    Move-Item -LiteralPath $component -Destination $output
    $createdComponent = $false
    Write-Output 'DISTRIBUTED_RUNTIME_COMPONENT_CHECK_COUNT=5'
    Write-Output 'DISTRIBUTED_RUNTIME_COMPONENT_EVIDENCE_GATE=PASS'
}
catch {
    if ($createdStaging -and (Test-Path -LiteralPath $staging)) { [IO.Directory]::Delete($staging, $true) }
    if ($createdComponent -and (Test-Path -LiteralPath $component)) { [IO.Directory]::Delete($component, $true) }
    throw
}
