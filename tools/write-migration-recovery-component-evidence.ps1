param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$CandidateImageDigest,
    [string]$MigrationRecoveryInputPath,
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$requiredChecks = @('data-dir-migration', 'backup', 'restore', 'rollback', 'rto-rpo')

function Get-RegularSnapshot([string]$Path, [long]$MaximumBytes, [string]$Label) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or
        $item.Length -gt $MaximumBytes) { throw "$Label is not a bounded regular file" }
    [pscustomobject]@{
        Path = $item.FullName; Bytes = [long]$item.Length
        Digest = 'sha256:' + (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-SnapshotUnchanged($Snapshot, [long]$MaximumBytes, [string]$Label) {
    $current = Get-RegularSnapshot $Snapshot.Path $MaximumBytes $Label
    if ($current.Bytes -ne $Snapshot.Bytes -or $current.Digest -cne $Snapshot.Digest) {
        throw "$Label changed during component assembly"
    }
}

function Write-CanonicalJson($Value, [string]$Path) {
    $json = (($Value | ConvertTo-Json -Depth 20) -replace "`r", '') + "`n"
    [IO.File]::WriteAllText($Path, $json, [Text.UTF8Encoding]::new($false))
}

function Invoke-MigrationGate([string]$InputPath, [string]$ReportPath) {
    $output = (& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') `
            -p tastegeo-compat-tests --bin migration-recovery-gate -- `
            --input $InputPath --output $ReportPath 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $ReportPath -PathType Leaf)) {
        throw 'migration/recovery production evidence did not pass'
    }
    Get-Content -LiteralPath $ReportPath -Raw | ConvertFrom-Json -Depth 16
}

function Assert-PassingReport($Report, [string]$Source, [string]$Image) {
    $actual = @($Report.PSObject.Properties.Name | Sort-Object)
    $expected = @(@(
            'schema_version', 'decision', 'reason', 'source_revision',
            'candidate_image_digest', 'source_data_dir_digest', 'migration_plan_digest',
            'backup_policy_digest', 'recovery_environment_digest', 'migrated_item_count',
            'backup_item_count', 'restored_item_count', 'rollback_item_count',
            'restore_milliseconds', 'rollback_milliseconds', 'observed_rpo_seconds'
        ) | Sort-Object)
    if (@(Compare-Object $actual $expected -SyncWindow 0).Count -ne 0 -or
        [int]$Report.schema_version -ne 1 -or [string]$Report.decision -cne 'pass' -or
        [string]$Report.reason -cne 'migration-recovery-passed' -or
        [string]$Report.source_revision -cne $Source -or
        [string]$Report.candidate_image_digest -cne $Image) {
        throw 'migration/recovery PASS report identity or shape is invalid'
    }
    foreach ($field in @(
            'candidate_image_digest', 'source_data_dir_digest', 'migration_plan_digest',
            'backup_policy_digest', 'recovery_environment_digest')) {
        if ([string]$Report.$field -cnotmatch '^sha256:[0-9a-f]{64}$') {
            throw 'migration/recovery PASS report digest is invalid'
        }
    }
    $counts = @(
        [uint64]$Report.migrated_item_count, [uint64]$Report.backup_item_count,
        [uint64]$Report.restored_item_count, [uint64]$Report.rollback_item_count
    )
    if ($counts[0] -eq 0 -or @($counts | Where-Object { $_ -ne $counts[0] }).Count -ne 0) {
        throw 'migration/recovery PASS report cardinality is invalid'
    }
}

function Write-OutputSet([string]$Directory, [string]$Source, [string]$Image,
    [string]$InputDigest, [string]$ReportDigest, $Report, $TypedInput) {
    if (Test-Path -LiteralPath $Directory) { throw 'migration component output directory already exists' }
    if ([int]$TypedInput.schema_version -ne 1 -or
        [string]$TypedInput.evidence.source_revision -cne $Source -or
        [string]$TypedInput.evidence.candidate_image_digest -cne $Image) {
        throw 'migration typed input identity is invalid'
    }
    [IO.Directory]::CreateDirectory($Directory) | Out-Null
    $artifacts = Join-Path $Directory 'artifacts'
    [IO.Directory]::CreateDirectory($artifacts) | Out-Null
    $common = [ordered]@{
        schema_version = 1; decision = 'pass'; source_revision = $Source
        candidate_image_digest = $Image; input_digest = $InputDigest; report_digest = $ReportDigest
        source_data_dir_digest = [string]$Report.source_data_dir_digest
        migration_plan_digest = [string]$Report.migration_plan_digest
        backup_policy_digest = [string]$Report.backup_policy_digest
        recovery_environment_digest = [string]$Report.recovery_environment_digest
    }
    $payloads = [ordered]@{
        'data-dir-migration' = [ordered]@{
            minimum_item_count = [uint64]$TypedInput.policy.minimum_item_count
            source_remained_read_only = [bool]$TypedInput.evidence.source_remained_read_only
            isolated_target_used = [bool]$TypedInput.evidence.isolated_target_used
            migration = $TypedInput.evidence.migration
        }
        'backup' = [ordered]@{
            minimum_item_count = [uint64]$TypedInput.policy.minimum_item_count
            backup = $TypedInput.evidence.backup
        }
        'restore' = [ordered]@{
            minimum_item_count = [uint64]$TypedInput.policy.minimum_item_count
            maximum_rto_milliseconds = [uint64]$TypedInput.policy.maximum_rto_milliseconds
            restore = $TypedInput.evidence.restore
        }
        'rollback' = [ordered]@{
            minimum_item_count = [uint64]$TypedInput.policy.minimum_item_count
            maximum_rto_milliseconds = [uint64]$TypedInput.policy.maximum_rto_milliseconds
            rollback = $TypedInput.evidence.rollback
        }
        'rto-rpo' = [ordered]@{
            maximum_rto_milliseconds = [uint64]$TypedInput.policy.maximum_rto_milliseconds
            maximum_rpo_seconds = [uint64]$TypedInput.policy.maximum_rpo_seconds
            restore_milliseconds = [uint64]$Report.restore_milliseconds
            rollback_milliseconds = [uint64]$Report.rollback_milliseconds
            observed_rpo_seconds = [uint64]$TypedInput.evidence.observed_rpo_seconds
        }
    }
    $checks = @()
    foreach ($checkId in $requiredChecks) {
        $payload = [ordered]@{}
        foreach ($entry in $common.GetEnumerator()) { $payload[$entry.Key] = $entry.Value }
        $payload['check_id'] = $checkId
        foreach ($entry in $payloads[$checkId].GetEnumerator()) { $payload[$entry.Key] = $entry.Value }
        $relative = "$checkId.json"
        $path = Join-Path $artifacts $relative
        Write-CanonicalJson $payload $path
        $checks += [ordered]@{
            id = $checkId; decision = 'pass'; relative_path = $relative
            evidence_digest = 'sha256:' + (Get-FileHash $path -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    }
    Write-CanonicalJson ([ordered]@{
            schema_version = 1; component_id = 'migration-backup-restore'
            source_revision = $Source; candidate_image_digest = $Image; checks = $checks
        }) (Join-Path $Directory 'migration-backup-restore-input.json')
}

function Invoke-ComponentGate([string]$Directory) {
    $report = Join-Path $Directory 'migration-backup-restore-report.json'
    $output = (& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') `
            -p tastegeo-compat-tests --bin component-evidence-gate -- `
            --input (Join-Path $Directory 'migration-backup-restore-input.json') `
            --policy (Join-Path $rust 'docs\release-component-policy.json') `
            --artifact-root (Join-Path $Directory 'artifacts') --output $report 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $report -PathType Leaf)) {
        throw 'migration component evidence gate failed'
    }
    $document = Get-Content $report -Raw | ConvertFrom-Json -Depth 16
    if ([string]$document.component_id -cne 'migration-backup-restore' -or
        [string]$document.decision -cne 'pass' -or [int]$document.check_count -ne 5) {
        throw 'migration component report is invalid'
    }
}

function Assert-OperationDetailBinding([string]$Directory, $TypedInput) {
    $artifacts = Join-Path $Directory 'artifacts'
    $migration = Get-Content -Raw -LiteralPath (Join-Path $artifacts 'data-dir-migration.json') | ConvertFrom-Json -Depth 20
    $backup = Get-Content -Raw -LiteralPath (Join-Path $artifacts 'backup.json') | ConvertFrom-Json -Depth 20
    $restore = Get-Content -Raw -LiteralPath (Join-Path $artifacts 'restore.json') | ConvertFrom-Json -Depth 20
    $rollback = Get-Content -Raw -LiteralPath (Join-Path $artifacts 'rollback.json') | ConvertFrom-Json -Depth 20
    $rtoRpo = Get-Content -Raw -LiteralPath (Join-Path $artifacts 'rto-rpo.json') | ConvertFrom-Json -Depth 20
    if ($null -eq $migration.migration -or $null -eq $migration.source_remained_read_only -or
        $null -eq $migration.isolated_target_used -or $null -eq $backup.backup -or
        $null -eq $restore.restore -or $null -eq $rollback.rollback -or
        $null -eq $rtoRpo.maximum_rto_milliseconds -or
        $null -eq $rtoRpo.maximum_rpo_seconds -or $null -eq $rtoRpo.observed_rpo_seconds) {
        throw 'migration component omits operation-detail binding'
    }
    $actualOperations = @($migration.migration, $backup.backup, $restore.restore, $rollback.rollback) |
        ConvertTo-Json -Depth 16 -Compress
    $expectedOperations = @(
        $TypedInput.evidence.migration, $TypedInput.evidence.backup,
        $TypedInput.evidence.restore, $TypedInput.evidence.rollback
    ) | ConvertTo-Json -Depth 16 -Compress
    if ($actualOperations -cne $expectedOperations -or
        [bool]$migration.source_remained_read_only -ne [bool]$TypedInput.evidence.source_remained_read_only -or
        [bool]$migration.isolated_target_used -ne [bool]$TypedInput.evidence.isolated_target_used -or
        [uint64]$migration.minimum_item_count -ne [uint64]$TypedInput.policy.minimum_item_count -or
        [uint64]$restore.maximum_rto_milliseconds -ne [uint64]$TypedInput.policy.maximum_rto_milliseconds -or
        [uint64]$rollback.maximum_rto_milliseconds -ne [uint64]$TypedInput.policy.maximum_rto_milliseconds -or
        [uint64]$rtoRpo.maximum_rpo_seconds -ne [uint64]$TypedInput.policy.maximum_rpo_seconds -or
        [uint64]$rtoRpo.observed_rpo_seconds -ne [uint64]$TypedInput.evidence.observed_rpo_seconds) {
        throw 'migration component operation-detail binding differs from typed input'
    }
}

function New-PassingInput([string]$Path, [string]$Source, [string]$Image) {
    $digest = { param([char]$Value) 'sha256:' + ([string]$Value * 64) }
    $operation = { param([char]$Value) [ordered]@{
            observed = $true; item_count = 2; error_count = 0; integrity_preserved = $true
            duration_milliseconds = 1; observation_digest = & $digest $Value
        } }
    Write-CanonicalJson ([ordered]@{
            schema_version = 1
            policy = [ordered]@{ expected_source_revision = $Source; expected_candidate_image_digest = $Image; minimum_item_count = 1; maximum_rto_milliseconds = 100; maximum_rpo_seconds = 0 }
            evidence = [ordered]@{
                source_revision = $Source; candidate_image_digest = $Image
                source_data_dir_digest = & $digest 'c'; migration_plan_digest = & $digest 'd'
                backup_policy_digest = & $digest 'e'; recovery_environment_digest = & $digest 'f'
                source_remained_read_only = $true; isolated_target_used = $true
                migration = & $operation '1'; backup = & $operation '2'; restore = & $operation '3'; rollback = & $operation '4'; observed_rpo_seconds = 0
            }
        }) $Path
}

if ($SelfTest) {
    $root = Join-Path ([IO.Path]::GetTempPath()) ("tastegeo-migration-component-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($root) | Out-Null
    try {
        $source = 'a' * 40; $image = 'sha256:' + ('b' * 64)
        $input = Join-Path $root 'input.json'; $gateReport = Join-Path $root 'gate-report.json'
        New-PassingInput $input $source $image
        $report = Invoke-MigrationGate $input $gateReport
        Assert-PassingReport $report $source $image
        $typedInput = Get-Content -Raw -LiteralPath $input | ConvertFrom-Json -Depth 20
        $component = Join-Path $root 'component'
        Write-OutputSet $component $source $image `
            ('sha256:' + (Get-FileHash $input -Algorithm SHA256).Hash.ToLowerInvariant()) `
            ('sha256:' + (Get-FileHash $gateReport -Algorithm SHA256).Hash.ToLowerInvariant()) `
            $report $typedInput
        Invoke-ComponentGate $component
        Assert-OperationDetailBinding $component $typedInput
        $signature = (& (Join-Path $PSScriptRoot 'verify-ssh-component-signature.ps1') -SelfTest `
                -SelfTestEvidencePath (Join-Path $component 'migration-backup-restore-report.json') `
                -SelfTestComponentId migration-backup-restore 2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or $signature -notmatch 'EXTERNAL_COMPONENT_SIGNATURE_INPUT_SELF_TEST=PASS') {
            throw 'migration component is incompatible with independent signature verification'
        }
        $componentInput = Join-Path $component 'migration-backup-restore-input.json'
        $weakened = Get-Content $componentInput -Raw | ConvertFrom-Json -Depth 16
        $weakened.checks = @($weakened.checks | Where-Object id -ne 'rto-rpo')
        Write-CanonicalJson $weakened $componentInput
        $missingOutput = (& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') `
                -p tastegeo-compat-tests --bin component-evidence-gate -- --input $componentInput `
                --policy (Join-Path $rust 'docs\release-component-policy.json') `
                --artifact-root (Join-Path $component 'artifacts') 2>&1 | Out-String)
        if ($LASTEXITCODE -eq 0) { throw 'migration component self-test accepted a missing check' }
        $overwriteRejected = $false
        try {
            Write-OutputSet $component $source $image ('sha256:' + ('1' * 64)) `
                ('sha256:' + ('2' * 64)) $report $typedInput
        } catch { $overwriteRejected = $true }
        if (-not $overwriteRejected) { throw 'migration component self-test accepted overwrite' }
    } finally {
        if (Test-Path $root) { [IO.Directory]::Delete($root, $true) }
    }
    Write-Output 'MIGRATION_RECOVERY_COMPONENT_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

$requiredArguments = @(
    $ExpectedSourceCommit, $CandidateImageDigest, $MigrationRecoveryInputPath, $OutputDirectory
)
if (@($requiredArguments | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'migration component evidence arguments are incomplete'
}
$head = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
$status = (& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedSourceCommit -or
    -not [string]::IsNullOrWhiteSpace($status)) {
    throw 'migration release evidence requires the exact clean Rust source revision'
}
$output = [IO.Path]::GetFullPath($OutputDirectory); $parent = Split-Path -Parent $output
if (-not (Test-Path $parent -PathType Container) -or (Test-Path $output)) {
    throw 'migration component output path is invalid'
}
$staging = Join-Path $parent ((Split-Path -Leaf $output) + ".staging-$PID")
if (Test-Path $staging) { throw 'migration component staging already exists' }
$componentStaging = Join-Path $parent ((Split-Path -Leaf $output) + ".component-$PID")
if (Test-Path $componentStaging) { throw 'migration component assembly staging already exists' }
$inputSnapshot = Get-RegularSnapshot $MigrationRecoveryInputPath 1MB 'migration/recovery input'
try {
    [IO.Directory]::CreateDirectory($staging) | Out-Null
    $gateReportPath = Join-Path $staging 'migration-recovery-gate-report.json'
    $report = Invoke-MigrationGate $inputSnapshot.Path $gateReportPath
    Assert-PassingReport $report $ExpectedSourceCommit $CandidateImageDigest
    $typedInput = Get-Content -Raw -LiteralPath $inputSnapshot.Path | ConvertFrom-Json -Depth 20
    $reportSnapshot = Get-RegularSnapshot $gateReportPath 1MB 'migration/recovery PASS report'
    Assert-SnapshotUnchanged $inputSnapshot 1MB 'migration/recovery input'
    Write-OutputSet $componentStaging $ExpectedSourceCommit $CandidateImageDigest `
        $inputSnapshot.Digest $reportSnapshot.Digest $report $typedInput
    Invoke-ComponentGate $componentStaging
    Assert-OperationDetailBinding $componentStaging $typedInput
    Assert-SnapshotUnchanged $inputSnapshot 1MB 'migration/recovery input'
    Assert-SnapshotUnchanged $reportSnapshot 1MB 'migration/recovery PASS report'
    $postStatus = (& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or -not [string]::IsNullOrWhiteSpace($postStatus)) {
        throw 'Rust source changed during migration component assembly'
    }
    Move-Item $gateReportPath (Join-Path $componentStaging 'migration-recovery-gate-report.json')
    [IO.Directory]::Delete($staging, $true)
    Move-Item $componentStaging $output
    Write-Output 'MIGRATION_RECOVERY_COMPONENT_CHECK_COUNT=5'
    Write-Output 'MIGRATION_RECOVERY_COMPONENT_EVIDENCE_GATE=PASS'
} catch {
    foreach ($path in @($staging, $componentStaging)) { if ($path -and (Test-Path $path)) { Remove-Item $path -Recurse -Force } }
    throw
}
