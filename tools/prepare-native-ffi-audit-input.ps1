param(
    [ValidatePattern('^[0-9a-f]{40}$')][string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')][string]$CandidateImageDigest,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')][string]$ExpectedAuditorIdentityDigest,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')][string]$ExpectedAuditorTrustRootDigest,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')][string]$BuilderIdentityDigest,
    [ValidateRange(0, 1000000)][uint32]$MaximumUnresolvedLowMediumFindings = 0,
    [string]$OutputPath,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$rustRoot = Split-Path -Parent $PSScriptRoot
$zeroDigest = 'sha256:' + ('0' * 64)

function Get-RegularSnapshot {
    param([string]$Path, [string]$Label)
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or
        $item.Length -gt 4MB) {
        throw "$Label is not a bounded regular file"
    }
    [pscustomobject]@{
        Path = $item.FullName
        Bytes = [long]$item.Length
        Digest = 'sha256:' + (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-Unchanged {
    param($Snapshot, [string]$Label)
    $current = Get-RegularSnapshot -Path $Snapshot.Path -Label $Label
    if ($current.Bytes -ne $Snapshot.Bytes -or $current.Digest -cne $Snapshot.Digest) {
        throw "$Label changed while preparing the audit input"
    }
}

function New-BoundAuditInput {
    param(
        [string]$Source,
        [string]$Image,
        [string]$CargoDigest,
        [string]$UnsafeInventoryDigest,
        [string]$NativeSourceInventoryDigest,
        [string]$AuditorDigest,
        [string]$TrustRootDigest,
        [string]$BuilderDigest,
        [uint32]$MaximumLowMedium
    )
    $scopeNames = @(
        'native_dependency_source', 'build_scripts_and_tools', 'binary_linkage',
        'decoder_database_ffi'
    )
    $scopes = @($scopeNames | ForEach-Object {
        [ordered]@{
            scope = $_
            reviewed = $false
            reviewed_item_count = 0
            finding_count = 0
            unresolved_low_medium_count = 0
            unresolved_high_critical_count = 0
            observation_digest = $zeroDigest
        }
    })
    [ordered]@{
        schema_version = 2
        policy = [ordered]@{
            expected_source_revision = $Source
            expected_candidate_image_digest = $Image
            expected_cargo_lock_digest = $CargoDigest
            expected_unsafe_ffi_inventory_digest = $UnsafeInventoryDigest
            expected_native_source_inventory_digest = $NativeSourceInventoryDigest
            expected_auditor_identity_digest = $AuditorDigest
            expected_auditor_trust_root_digest = $TrustRootDigest
            maximum_unresolved_low_medium_findings = $MaximumLowMedium
        }
        evidence = [ordered]@{
            source_revision = $Source
            candidate_image_digest = $Image
            cargo_lock_digest = $CargoDigest
            unsafe_ffi_inventory_digest = $UnsafeInventoryDigest
            native_source_inventory_digest = $NativeSourceInventoryDigest
            auditor_identity_digest = $AuditorDigest
            builder_identity_digest = $BuilderDigest
            audit_statement_digest = $zeroDigest
            auditor_signature_digest = $zeroDigest
            auditor_signature_verification = 'not_verified'
            auditor_verifier_digest = $zeroDigest
            auditor_trust_root_digest = $TrustRootDigest
            scopes = $scopes
        }
    }
}

function Write-NewJson {
    param($Document, [string]$Path)
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes(
        (($Document | ConvertTo-Json -Depth 20) -replace "`r", '') + "`n")
    $stream = $null
    try {
        $stream = [IO.FileStream]::new(
            $Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    }
    finally {
        if ($null -ne $stream) { $stream.Dispose() }
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Assert-HoldInput {
    param([string]$Path)
    $report = "$Path.report-should-not-exist"
    if (Test-Path -LiteralPath $report) { throw 'native FFI HOLD probe output already exists' }
    $null = & cargo run --quiet --manifest-path (Join-Path $rustRoot 'Cargo.toml') `
        -p tastegeo-compat-tests --bin native-ffi-audit-gate -- --input $Path --output $report 2>&1
    if ($LASTEXITCODE -ne 3 -or (Test-Path -LiteralPath $report)) {
        throw 'prepared native FFI input is not HOLD-safe'
    }
}

if ($SelfTest) {
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) (
        "tastegeo-native-ffi-input-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporaryRoot) | Out-Null
    try {
        $output = Join-Path $temporaryRoot 'audit-input.json'
        $document = New-BoundAuditInput -Source ('a' * 40) -Image ('sha256:' + ('b' * 64)) `
            -CargoDigest ('sha256:' + ('c' * 64)) `
            -UnsafeInventoryDigest ('sha256:' + ('d' * 64)) `
            -NativeSourceInventoryDigest ('sha256:' + ('e' * 64)) `
            -AuditorDigest ('sha256:' + ('f' * 64)) `
            -TrustRootDigest ('sha256:' + ('1' * 64)) `
            -BuilderDigest ('sha256:' + ('2' * 64)) -MaximumLowMedium 0
        Write-NewJson -Document $document -Path $output
        Assert-HoldInput -Path $output
        $overwriteRejected = $false
        try { Write-NewJson -Document $document -Path $output } catch { $overwriteRejected = $true }
        if (-not $overwriteRejected) { throw 'native FFI input preparation overwrote output' }
    }
    finally {
        if (Test-Path -LiteralPath $temporaryRoot) { [IO.Directory]::Delete($temporaryRoot, $true) }
    }
    Write-Output 'NATIVE_FFI_AUDIT_INPUT_SELF_TEST=PASS'
    exit 0
}

$required = @(
    $ExpectedSourceCommit, $CandidateImageDigest, $ExpectedAuditorIdentityDigest,
    $ExpectedAuditorTrustRootDigest, $BuilderIdentityDigest, $OutputPath
)
if (@($required | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'native FFI audit input arguments are incomplete'
}
$head = (& git -C $rustRoot rev-parse HEAD 2>$null | Out-String).Trim()
$status = (& git -C $rustRoot status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedSourceCommit -or
    -not [string]::IsNullOrWhiteSpace($status)) {
    throw 'native FFI audit input requires exact clean Rust source'
}
$cargo = Get-RegularSnapshot -Path (Join-Path $rustRoot 'Cargo.lock') -Label 'Cargo lock'
$unsafe = Get-RegularSnapshot -Path (Join-Path $rustRoot 'docs\unsafe-ffi-inventory.json') `
    -Label 'unsafe FFI inventory'
$native = Get-RegularSnapshot -Path (Join-Path $rustRoot 'docs\native-source-inventory.json') `
    -Label 'native source inventory'
$output = [IO.Path]::GetFullPath($OutputPath)
$parent = Split-Path -Parent $output
if (-not (Test-Path -LiteralPath $parent -PathType Container) -or
    (Test-Path -LiteralPath $output)) {
    throw 'native FFI audit output path is invalid'
}
$document = New-BoundAuditInput -Source $ExpectedSourceCommit -Image $CandidateImageDigest `
    -CargoDigest $cargo.Digest -UnsafeInventoryDigest $unsafe.Digest `
    -NativeSourceInventoryDigest $native.Digest -AuditorDigest $ExpectedAuditorIdentityDigest `
    -TrustRootDigest $ExpectedAuditorTrustRootDigest -BuilderDigest $BuilderIdentityDigest `
    -MaximumLowMedium $MaximumUnresolvedLowMediumFindings
Write-NewJson -Document $document -Path $output
try {
    Assert-Unchanged -Snapshot $cargo -Label 'Cargo lock'
    Assert-Unchanged -Snapshot $unsafe -Label 'unsafe FFI inventory'
    Assert-Unchanged -Snapshot $native -Label 'native source inventory'
    Assert-HoldInput -Path $output
}
catch {
    if (Test-Path -LiteralPath $output) { [IO.File]::Delete($output) }
    throw
}
Write-Output 'NATIVE_FFI_AUDIT_INPUT_SCHEMA=2'
Write-Output 'NATIVE_FFI_AUDIT_INPUT_STATE=HOLD'
