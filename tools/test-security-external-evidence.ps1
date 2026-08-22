param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedCandidateImageDigest,
    [string]$ProductionDistributedReportPath,
    [string]$NativeFfiAuditReportPath,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$rustRoot = Split-Path -Parent $PSScriptRoot
$nativeScopes = @(
    'native_dependency_source', 'build_scripts_and_tools', 'binary_linkage',
    'decoder_database_ffi'
)

function Get-RegularSnapshot([string]$Path, [string]$Label) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or
        $item.Length -gt 2MB) {
        throw "$Label is not a bounded regular file"
    }
    [pscustomobject]@{
        Path = $item.FullName
        Bytes = [long]$item.Length
        Digest = 'sha256:' + (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-UniqueJsonKeys {
    param([System.Text.Json.JsonElement]$Element, [int]$Depth = 0)
    if ($Depth -gt 32) { throw 'security external report JSON depth exceeds policy' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) {
                throw 'security external report contains a duplicate key'
            }
            Assert-UniqueJsonKeys $property.Value ($Depth + 1)
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        foreach ($item in $Element.EnumerateArray()) {
            Assert-UniqueJsonKeys $item ($Depth + 1)
        }
    }
}

function Read-StrictJson($Snapshot) {
    $bytes = [IO.File]::ReadAllBytes($Snapshot.Path)
    $actualDigest = 'sha256:' + [Convert]::ToHexString(
        [Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    if ($bytes.Length -ne $Snapshot.Bytes -or $actualDigest -cne $Snapshot.Digest) {
        [Array]::Clear($bytes, 0, $bytes.Length)
        throw 'security external report changed before parsing'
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
        throw 'security external report is not strict UTF-8 JSON'
    } finally {
        if ($null -ne $document) { $document.Dispose() }
        $memory.Dispose()
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Assert-ExactProperties($Value, [string[]]$Expected, [string]$Label) {
    $actual = @($Value.PSObject.Properties.Name | Sort-Object)
    $wanted = @($Expected | Sort-Object)
    if (@(Compare-Object $actual $wanted -SyncWindow 0).Count -ne 0) {
        throw "$Label property set is invalid"
    }
}

function Assert-Digest([object]$Value, [string]$Label) {
    if ([string]$Value -cnotmatch '^sha256:[0-9a-f]{64}$') { throw "$Label digest is invalid" }
}

function Test-DistributedReport($Report, [string]$Source, [string]$Image) {
    Assert-ExactProperties $Report @(
        'schema_version', 'decision', 'reason', 'source_revision',
        'candidate_image_digest', 'deployment_manifest_digest', 'identity_policy_digest',
        'edge_policy_digest', 'previous_image_digest', 'node_count', 'failure_domain_count',
        'safe_read_count', 'identity_check_count', 'edge_limit_check_count',
        'shared_state_operation_count'
    ) 'production distributed report'
    if ([int]$Report.schema_version -ne 2 -or [string]$Report.decision -cne 'pass' -or
        [string]$Report.reason -cne 'production-distributed-gate-passed' -or
        [string]$Report.source_revision -cne $Source -or
        [string]$Report.candidate_image_digest -cne $Image) {
        throw 'production distributed report decision or identity is invalid'
    }
    foreach ($field in @(
            'candidate_image_digest', 'deployment_manifest_digest', 'identity_policy_digest',
            'edge_policy_digest', 'previous_image_digest')) {
        Assert-Digest $Report.$field "production distributed $field"
    }
    if ([string]$Report.previous_image_digest -ceq $Image -or
        [uint64]$Report.node_count -lt 2 -or [uint64]$Report.failure_domain_count -lt 2 -or
        [uint64]$Report.failure_domain_count -gt [uint64]$Report.node_count -or
        [uint64]$Report.safe_read_count -lt [uint64]$Report.node_count -or
        [uint64]$Report.identity_check_count -lt (2 * [uint64]$Report.node_count) -or
        [uint64]$Report.edge_limit_check_count -lt [uint64]$Report.node_count -or
        [uint64]$Report.shared_state_operation_count -eq 0) {
        throw 'production distributed report cardinality is invalid'
    }
}

function Test-NativeFfiReport(
    $Report,
    [string]$Source,
    [string]$Image,
    [string]$CargoLockDigest,
    [string]$UnsafeFfiInventoryDigest,
    [string]$NativeSourceInventoryDigest
) {
    Assert-ExactProperties $Report @(
        'schema_version', 'decision', 'reason', 'source_revision',
        'candidate_image_digest', 'cargo_lock_digest', 'unsafe_ffi_inventory_digest',
        'native_source_inventory_digest',
        'auditor_identity_digest', 'builder_identity_digest', 'audit_statement_digest',
        'auditor_signature_digest', 'auditor_signature_verification',
        'auditor_verifier_digest', 'auditor_trust_root_digest', 'scopes',
        'reviewed_scope_count', 'reviewed_item_count', 'finding_count',
        'unresolved_low_medium_count', 'unresolved_high_critical_count'
    ) 'native FFI audit report'
    if ([int]$Report.schema_version -ne 2 -or [string]$Report.decision -cne 'pass' -or
        [string]$Report.reason -cne 'native-ffi-audit-passed' -or
        [string]$Report.source_revision -cne $Source -or
        [string]$Report.candidate_image_digest -cne $Image -or
        [string]$Report.cargo_lock_digest -cne $CargoLockDigest -or
        [string]$Report.unsafe_ffi_inventory_digest -cne $UnsafeFfiInventoryDigest -or
        [string]$Report.native_source_inventory_digest -cne $NativeSourceInventoryDigest -or
        [string]$Report.auditor_signature_verification -cne 'verified') {
        throw 'native FFI audit report decision or identity is invalid'
    }
    foreach ($field in @(
            'candidate_image_digest', 'cargo_lock_digest', 'unsafe_ffi_inventory_digest',
            'native_source_inventory_digest',
            'auditor_identity_digest', 'builder_identity_digest', 'audit_statement_digest',
            'auditor_signature_digest', 'auditor_verifier_digest', 'auditor_trust_root_digest')) {
        Assert-Digest $Report.$field "native FFI $field"
    }
    if ([string]$Report.auditor_identity_digest -ceq [string]$Report.builder_identity_digest) {
        throw 'native FFI audit is not independent'
    }
    $scopes = @($Report.scopes)
    if ($scopes.Count -ne $nativeScopes.Count -or
        [uint64]$Report.reviewed_scope_count -ne [uint64]$nativeScopes.Count) {
        throw 'native FFI audit scope cardinality is invalid'
    }
    $observed = @{}
    [uint64]$reviewedItems = 0
    [uint64]$findings = 0
    [uint64]$unresolvedLowMedium = 0
    [uint64]$unresolvedHighCritical = 0
    foreach ($scope in $scopes) {
        Assert-ExactProperties $scope @(
            'scope', 'reviewed', 'reviewed_item_count', 'finding_count',
            'unresolved_low_medium_count', 'unresolved_high_critical_count',
            'observation_digest'
        ) 'native FFI scope'
        $scopeId = [string]$scope.scope
        if ($scopeId -notin $nativeScopes -or $observed.ContainsKey($scopeId) -or
            $scope.reviewed -ne $true -or [uint64]$scope.reviewed_item_count -eq 0) {
            throw 'native FFI audit scope is invalid'
        }
        Assert-Digest $scope.observation_digest 'native FFI observation'
        $observed[$scopeId] = $true
        $reviewedItems += [uint64]$scope.reviewed_item_count
        $findings += [uint64]$scope.finding_count
        $unresolvedLowMedium += [uint64]$scope.unresolved_low_medium_count
        $unresolvedHighCritical += [uint64]$scope.unresolved_high_critical_count
    }
    if ($reviewedItems -ne [uint64]$Report.reviewed_item_count -or
        $findings -ne [uint64]$Report.finding_count -or
        $unresolvedLowMedium -ne [uint64]$Report.unresolved_low_medium_count -or
        $unresolvedHighCritical -ne [uint64]$Report.unresolved_high_critical_count -or
        $unresolvedHighCritical -ne 0) {
        throw 'native FFI audit aggregate counters are invalid'
    }
}

function Write-TestJson($Value, [string]$Path) {
    $json = (($Value | ConvertTo-Json -Depth 16) -replace "`r", '') + "`n"
    [IO.File]::WriteAllText($Path, $json, [Text.UTF8Encoding]::new($false))
}

function New-TestReports([string]$Directory, [string]$Source, [string]$Image) {
    $digest = { param([char]$Character) 'sha256:' + ([string]$Character * 64) }
    $distributed = [ordered]@{
        schema_version = 2; decision = 'pass'; reason = 'production-distributed-gate-passed'
        source_revision = $Source; candidate_image_digest = $Image
        deployment_manifest_digest = & $digest 'c'; identity_policy_digest = & $digest 'd'
        edge_policy_digest = & $digest 'e'; previous_image_digest = & $digest 'f'
        node_count = 2; failure_domain_count = 2; safe_read_count = 2
        identity_check_count = 4; edge_limit_check_count = 2; shared_state_operation_count = 1
    }
    $scopes = @($nativeScopes | ForEach-Object {
            [ordered]@{
                scope = $_; reviewed = $true; reviewed_item_count = 1; finding_count = 0
                unresolved_low_medium_count = 0; unresolved_high_critical_count = 0
                observation_digest = & $digest '9'
            }
        })
    $native = [ordered]@{
        schema_version = 2; decision = 'pass'; reason = 'native-ffi-audit-passed'
        source_revision = $Source; candidate_image_digest = $Image
        cargo_lock_digest = & $digest '1'
        unsafe_ffi_inventory_digest = & $digest '2'
        native_source_inventory_digest = & $digest '0'
        auditor_identity_digest = & $digest '3'; builder_identity_digest = & $digest '4'
        audit_statement_digest = & $digest '5'; auditor_signature_digest = & $digest '6'
        auditor_signature_verification = 'verified'; auditor_verifier_digest = & $digest '7'
        auditor_trust_root_digest = & $digest '8'; scopes = $scopes
        reviewed_scope_count = 4; reviewed_item_count = 4; finding_count = 0
        unresolved_low_medium_count = 0; unresolved_high_critical_count = 0
    }
    $distributedPath = Join-Path $Directory 'distributed.json'
    $nativePath = Join-Path $Directory 'native.json'
    Write-TestJson $distributed $distributedPath
    Write-TestJson $native $nativePath
    [pscustomobject]@{ Distributed = $distributedPath; Native = $nativePath }
}

if ($SelfTest) {
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) (
        "tastegeo-security-external-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporaryRoot) | Out-Null
    try {
        $source = 'a' * 40
        $image = 'sha256:' + ('b' * 64)
        $cargoDigest = 'sha256:' + ('1' * 64)
        $unsafeDigest = 'sha256:' + ('2' * 64)
        $nativeSourceDigest = 'sha256:' + ('0' * 64)
        $paths = New-TestReports $temporaryRoot $source $image
        Test-DistributedReport (Read-StrictJson (Get-RegularSnapshot $paths.Distributed 'test distributed')) $source $image
        Test-NativeFfiReport (Read-StrictJson (Get-RegularSnapshot $paths.Native 'test native')) `
            $source $image $cargoDigest $unsafeDigest $nativeSourceDigest
        $native = Get-Content -LiteralPath $paths.Native -Raw | ConvertFrom-Json -Depth 16
        $native.unresolved_high_critical_count = 1
        Write-TestJson $native $paths.Native
        $regressionRejected = $false
        try {
            Test-NativeFfiReport (Read-StrictJson (Get-RegularSnapshot $paths.Native 'test native')) `
                $source $image $cargoDigest $unsafeDigest $nativeSourceDigest
        } catch { $regressionRejected = $true }
        if (-not $regressionRejected) { throw 'security external evidence self-test accepted a regression' }
        $paths = New-TestReports $temporaryRoot $source $image
        $inventoryDriftRejected = $false
        try {
            Test-NativeFfiReport (Read-StrictJson (Get-RegularSnapshot $paths.Native 'test native')) `
                $source $image $cargoDigest ('sha256:' + ('f' * 64)) $nativeSourceDigest
        } catch { $inventoryDriftRejected = $true }
        if (-not $inventoryDriftRejected) {
            throw 'security external evidence self-test accepted inventory drift'
        }
        $spliceRejected = $false
        try {
            Test-DistributedReport (Read-StrictJson (Get-RegularSnapshot $paths.Distributed 'test distributed')) ('0' * 40) $image
        } catch { $spliceRejected = $true }
        if (-not $spliceRejected) { throw 'security external evidence self-test accepted a cross-source splice' }
    } finally {
        if (Test-Path -LiteralPath $temporaryRoot) { [IO.Directory]::Delete($temporaryRoot, $true) }
    }
    Write-Output 'SECURITY_EXTERNAL_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

$required = @(
    $ExpectedSourceCommit, $ExpectedCandidateImageDigest, $ProductionDistributedReportPath,
    $NativeFfiAuditReportPath
)
if (@($required | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'security external evidence arguments are incomplete'
}
$distributedSnapshot = Get-RegularSnapshot $ProductionDistributedReportPath 'production distributed report'
$nativeSnapshot = Get-RegularSnapshot $NativeFfiAuditReportPath 'native FFI audit report'
$cargoLockSnapshot = Get-RegularSnapshot (Join-Path $rustRoot 'Cargo.lock') 'Cargo lock'
$unsafeInventorySnapshot = Get-RegularSnapshot `
    (Join-Path $rustRoot 'docs\unsafe-ffi-inventory.json') 'unsafe FFI inventory'
$nativeSourceInventorySnapshot = Get-RegularSnapshot `
    (Join-Path $rustRoot 'docs\native-source-inventory.json') 'native source inventory'
Test-DistributedReport (Read-StrictJson $distributedSnapshot) $ExpectedSourceCommit $ExpectedCandidateImageDigest
Test-NativeFfiReport (Read-StrictJson $nativeSnapshot) $ExpectedSourceCommit `
    $ExpectedCandidateImageDigest $cargoLockSnapshot.Digest $unsafeInventorySnapshot.Digest `
    $nativeSourceInventorySnapshot.Digest
Write-Output 'SECURITY_EXTERNAL_DISTRIBUTED_GATE=PASS'
Write-Output 'SECURITY_EXTERNAL_NATIVE_FFI_GATE=PASS'
Write-Output 'SECURITY_EXTERNAL_EVIDENCE_GATE=PASS'
