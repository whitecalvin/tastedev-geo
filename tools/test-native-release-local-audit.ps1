$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$path = Join-Path $rust 'docs\evidence\native-release-v0.1.3-local-audit.json'
$audit = Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 32

if ([int]$audit.schema_version -ne 1 -or
    [string]$audit.profile_id -cne 'native-windows-v1' -or
    [bool]$audit.release_evidence -or
    [string]$audit.decision -cne 'hold' -or
    [string]$audit.release_revision -cne '0fed47ab71a924cd43fa3e6509f0f9bcfd810401') {
    throw 'native release local audit identity is invalid'
}

$expected = @(
    'NATIVE-BUILD',
    'OGC-CONFORMANCE',
    'DIFFERENTIAL-COMPATIBILITY',
    'NATIVE-SECURITY',
    'WINDOWS-NATIVE-RUNTIME',
    'NATIVE-ROLLOUT',
    'MIGRATION-BACKUP-RESTORE',
    'NATIVE-SUPPLY-CHAIN',
    'REVISION-4-ENDURANCE'
)
$actual = @($audit.gates | ForEach-Object { [string]$_.id })
if (($actual -join ',') -cne ($expected -join ',') -or
    @($audit.gates | Where-Object { [string]$_.local_state -ceq 'pass' }).Count -ne 4 -or
    @($audit.gates | Where-Object { [string]$_.local_state -ceq 'hold' }).Count -ne 5) {
    throw 'native release local audit gate state is invalid'
}

$bindings = @(
    @{ Path = 'artifacts\release\windows-x86_64\tastegeo-server.exe'; Digest = $audit.package.windows_binary_sha256 },
    @{ Path = 'artifacts\release\windows-x86_64\release-entry-windows-x86_64.json'; Digest = $audit.package.windows_release_entry_sha256 },
    @{ Path = 'artifacts\release\windows-x86_64\tastegeo-windows-sbom.cdx.json'; Digest = $audit.package.windows_sbom_sha256 },
    @{ Path = 'artifacts\release\linux-x86_64\tastegeo-linux-sbom.cdx.json'; Digest = $audit.package.linux_sbom_sha256 },
    @{ Path = 'Cargo.lock'; Digest = $audit.package.cargo_lock_sha256 },
    @{ Path = 'release.windows.json'; Digest = $audit.package.config_sha256 },
    @{ Path = 'artifacts\release\SHA256SUMS.txt'; Digest = $audit.package.aggregate_manifest_sha256 },
    @{ Path = 'docs\evidence\windows-native-v0.1.3-local-attempt1.json'; Digest = $audit.local_runtime_diagnostic.sha256 },
    @{ Path = 'docs\evidence\windows-service-v0.1.3-attempt1-preflight.json'; Digest = $audit.windows_service_preflight.sha256 },
    @{ Path = 'docs\evidence\windows-service-v0.1.3-attempt1.json'; Digest = $audit.windows_service_attempt1.sha256 },
    @{ Path = 'docs\evidence\windows-service-v0.1.3-attempt1-events.json'; Digest = $audit.windows_service_attempt1.event_sha256 },
    @{ Path = 'docs\evidence\windows-service-v0.1.3-attempt2-failure.json'; Digest = $audit.windows_service_attempt2_failure.sha256 },
    @{ Path = 'docs\evidence\windows-service-v0.1.3-attempt3-preflight.json'; Digest = $audit.windows_service_attempt3.preflight_sha256 },
    @{ Path = 'docs\evidence\windows-service-v0.1.3-attempt3.json'; Digest = $audit.windows_service_attempt3.sha256 },
    @{ Path = 'docs\evidence\windows-service-v0.1.3-attempt3-events.json'; Digest = $audit.windows_service_attempt3.event_sha256 },
    @{ Path = 'docs\evidence\native-rollout-v0.1.3-local-attempt1.json'; Digest = $audit.local_rollout_attempt1.sha256 },
    @{ Path = 'docs\evidence\native-migration-v0.1.3-local-attempt1.json'; Digest = $audit.local_migration_attempt1.sha256 },
    @{ Path = 'docs\unsafe-ffi-inventory.json'; Digest = $audit.local_ffi_inventory.unsafe_ffi_inventory_sha256 },
    @{ Path = 'docs\custom-build-source-inventory.json'; Digest = $audit.local_ffi_inventory.custom_build_source_inventory_sha256 },
    @{ Path = 'docs\native-source-inventory.json'; Digest = $audit.local_ffi_inventory.native_source_inventory_sha256 },
    @{ Path = 'docs\build-helper-source-inventory.json'; Digest = $audit.local_ffi_inventory.build_helper_source_inventory_sha256 }
)
foreach ($binding in $bindings) {
    $file = Join-Path $rust $binding.Path
    if (-not (Test-Path -LiteralPath $file -PathType Leaf) -or
        (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() -cne
            [string]$binding.Digest) {
        throw "native release local audit binding differs: $($binding.Path)"
    }
}

Write-Output 'NATIVE_RELEASE_LOCAL_AUDIT_BOUND_FILE_COUNT=21'
Write-Output 'NATIVE_RELEASE_LOCAL_AUDIT_PASS_GATE_COUNT=4'
Write-Output 'NATIVE_RELEASE_LOCAL_AUDIT_HOLD_GATE_COUNT=5'
Write-Output 'NATIVE_RELEASE_LOCAL_AUDIT_GATE=HOLD'
