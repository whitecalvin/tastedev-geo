param()

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$profilePath = Join-Path $rust 'docs\native-release-profile.json'
$adrPath = Join-Path $rust 'docs\adr\0502-native-first-release-profile.md'
$runbookPath = Join-Path $rust 'docs\operations\native-deployment.md'
$matrixPath = Join-Path $rust 'docs\deployment-compatibility-matrix.json'

foreach ($path in @($profilePath, $adrPath, $runbookPath, $matrixPath)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "required native release contract is missing: $([IO.Path]::GetFileName($path))"
    }
}

$matrix = Get-Content -LiteralPath $matrixPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 20
if ([int]$matrix.schema_version -ne 1 -or
    [string]$matrix.release_profile -cne 'native-windows-v1') {
    throw 'deployment compatibility matrix identity is invalid'
}
$matrixPlatforms = @{}
foreach ($platform in $matrix.platforms) {
    $matrixPlatforms[[string]$platform.id] = [string]$platform.status
}
if ($matrixPlatforms['windows-x86_64'] -cne 'verification-required' -or
    $matrixPlatforms['linux-x86_64'] -cne 'preview' -or
    $matrixPlatforms['macos-x86_64'] -cne 'preview' -or
    $matrixPlatforms['macos-aarch64'] -cne 'preview' -or
    $matrixPlatforms['container-oci'] -cne 'deferred' -or
    $matrixPlatforms['kubernetes'] -cne 'deferred') {
    throw 'deployment compatibility matrix drifted'
}

$profile = Get-Content -LiteralPath $profilePath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 20
if ([int]$profile.schema_version -ne 1 -or
    [string]$profile.profile_id -cne 'native-windows-v1' -or
    [string]$profile.status -cne 'active') {
    throw 'native release profile identity is invalid'
}
if (-not [bool]$profile.preserve_existing_evidence -or
    [bool]$profile.container_runtime_required) {
    throw 'native release profile changed evidence preservation or container requirement'
}

$required = @($profile.required_gates | ForEach-Object { [string]$_.id })
$expectedRequired = @(
    'NATIVE-BUILD',
    'OGC-CONFORMANCE',
    'DIFFERENTIAL-COMPATIBILITY',
    'NATIVE-SECURITY',
    'WINDOWS-NATIVE-RUNTIME',
    'NATIVE-ROLLOUT',
    'MIGRATION-BACKUP-RESTORE',
    'NATIVE-SUPPLY-CHAIN',
    'REVISION-4-ENDURANCE',
    'FINAL-ACCEPTANCE'
)
if (($required -join ',') -cne ($expectedRequired -join ',')) {
    throw 'native required gate order drifted'
}

$deferred = @($profile.deferred_gates | ForEach-Object { [string]$_.id } | Sort-Object)
$expectedDeferred = @(
    'DIST-001',
    'KUBERNETES-AUTOMATIC-ROLLBACK',
    'KUBERNETES-CANARY',
    'KUBERNETES-MULTI-ZONE',
    'KUBERNETES-NETWORK-PARTITION',
    'PRODUCTION-OCI-RUNTIME'
) | Sort-Object
if (($deferred -join ',') -cne ($expectedDeferred -join ',')) {
    throw 'native deferred gate set drifted'
}
if (@($profile.deferred_gates | Where-Object { [string]$_.status -cne 'deferred' }).Count -ne 0) {
    throw 'a deferred deployment gate was promoted'
}

$platforms = @{}
foreach ($platform in $profile.platforms) {
    $platforms[[string]$platform.id] = [string]$platform.support
}
if ($platforms['windows-x86_64'] -cne 'required' -or
    $platforms['linux-x86_64'] -cne 'preview' -or
    $platforms['macos-x86_64'] -cne 'preview' -or
    $platforms['macos-aarch64'] -cne 'preview') {
    throw 'native platform support policy drifted'
}

$endurance = @($profile.required_gates | Where-Object { $_.id -ceq 'REVISION-4-ENDURANCE' })
$acceptance = @($profile.required_gates | Where-Object { $_.id -ceq 'FINAL-ACCEPTANCE' })
if ($endurance.Count -ne 1 -or $acceptance.Count -ne 1 -or
    [int]$endurance[0].order -ge [int]$acceptance[0].order -or
    -not [bool]$endurance[0].explicit_authorization_required -or
    [int]$endurance[0].duration_seconds -ne 86400) {
    throw 'revision 4 terminal gate contract drifted'
}

$adr = Get-Content -LiteralPath $adrPath -Raw -Encoding UTF8
$runbook = Get-Content -LiteralPath $runbookPath -Raw -Encoding UTF8
foreach ($token in @('Windows x86_64', 'DEFERRED', 'revision 4', 'existing evidence')) {
    if (-not $adr.Contains($token, [StringComparison]::OrdinalIgnoreCase)) {
        throw "native release ADR is missing token: $token"
    }
}
foreach ($token in @('Windows Service', 'systemd', 'launchd', 'read-only', 'graceful shutdown')) {
    if (-not $runbook.Contains($token, [StringComparison]::OrdinalIgnoreCase)) {
        throw "native deployment runbook is missing token: $token"
    }
}

Write-Output 'NATIVE_RELEASE_PROFILE_POLICY=PASS'
Write-Output "NATIVE_RELEASE_REQUIRED_GATE_COUNT=$($required.Count)"
Write-Output "NATIVE_RELEASE_DEFERRED_GATE_COUNT=$($deferred.Count)"
Write-Output "NATIVE_RELEASE_PLATFORM_COUNT=$($platforms.Count)"
