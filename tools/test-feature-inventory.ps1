$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$inventoryPath = Join-Path $rust 'docs\feature-inventory.json'
if (-not (Test-Path -LiteralPath $inventoryPath -PathType Leaf)) {
    throw 'canonical feature inventory is missing'
}
$item = Get-Item -LiteralPath $inventoryPath -Force
if ($item.LinkType -or $item.Length -le 0 -or $item.Length -gt 1MB) {
    throw 'canonical feature inventory is invalid'
}

$inventory = Get-Content -LiteralPath $inventoryPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 100
if ($inventory.schema_version -ne 1 -or $inventory.profile -cne 'core-required' -or
    $inventory.release_evidence -ne $false) {
    throw 'canonical feature inventory header is invalid'
}
$features = @($inventory.features)
if ($features.Count -lt 10) { throw 'canonical feature inventory is unexpectedly small' }

$ids = @($features | ForEach-Object id)
if (@($ids | Sort-Object -Unique).Count -ne $ids.Count -or
    @($ids | Where-Object { $_ -notmatch '^[A-Z]+-[0-9]{3}$' }).Count -gt 0) {
    throw 'canonical feature inventory IDs are invalid or duplicated'
}
foreach ($feature in $features) {
    if ([string]::IsNullOrWhiteSpace([string]$feature.category) -or
        [string]::IsNullOrWhiteSpace([string]$feature.name) -or
        [string]$feature.source_state -cne 'present' -or
        [string]$feature.release_state -notin @('hold', 'partial', 'verified') -or
        @($feature.crates).Count -eq 0) {
        throw "canonical feature inventory entry is invalid: $($feature.id)"
    }
}

$workspaceCrates = @(Get-ChildItem -LiteralPath (Join-Path $rust 'crates') -Directory |
    Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'Cargo.toml') -PathType Leaf } |
    ForEach-Object {
        if ($_.Name -cnotmatch '^tastegeo-(?<logical>[a-z0-9]+(?:-[a-z0-9]+)*)$') {
            throw "workspace crate directory does not follow tastegeo-<logical-name>: $($_.Name)"
        }
        $_.Name
    } | Sort-Object)
$ownedCrates = @($features | ForEach-Object crates | Sort-Object)
if (($workspaceCrates -join "`n") -cne ($ownedCrates -join "`n")) {
    throw 'canonical feature inventory does not own every workspace crate exactly once'
}

$matrix = Get-Content -LiteralPath (Join-Path $rust 'docs\differential-compatibility-matrix.json') `
    -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 100
if ([string]$matrix.feature_inventory -cne 'docs/feature-inventory.json' -or
    [string]$matrix.environment_preflight -cne
        'tools/test-release-environment-preflight.ps1' -or
    [string]$matrix.environment_template -cne 'docs/release.env.example' -or
    [string]$matrix.environment_identity_producer -cne
        'tools/write-differential-environment-identity.ps1' -or
    [string]$matrix.environment_identity_validation -cne
        'strict-no-userinfo-query-fragment') {
    throw 'compatibility matrix is not bound to its inventory and environment preflight'
}
$compat = @($features | Where-Object id -CEQ 'COMPAT-001')
if ($compat.Count -ne 1 -or
    @($compat[0].verification_tools) -cnotcontains
        'tools/test-release-environment-preflight-policy.ps1' -or
    @($compat[0].verification_tools) -cnotcontains
        'tools/test-release-environment-template.ps1' -or
    @($compat[0].verification_tools) -cnotcontains
        'tools/test-differential-environment-identity-policy.ps1' -or
    [string]$compat[0].environment_identity_validation -cne
        'strict-no-userinfo-query-fragment') {
    throw 'compatibility feature omits the release environment preflight contract'
}
$matrixIds = @($matrix.cases | ForEach-Object id | Sort-Object)
$inventoryMatrixIds = @($features | ForEach-Object compatibility_case_ids |
    Sort-Object -Unique)
if (($matrixIds -join "`n") -cne ($inventoryMatrixIds -join "`n")) {
    throw 'canonical feature inventory does not reference the complete compatibility matrix'
}

Write-Output "FEATURE_INVENTORY_FEATURE_COUNT=$($features.Count)"
Write-Output "FEATURE_INVENTORY_CRATE_COUNT=$($workspaceCrates.Count)"
Write-Output "FEATURE_INVENTORY_COMPATIBILITY_CASE_COUNT=$($matrixIds.Count)"
Write-Output 'FEATURE_INVENTORY_GATE=PASS'
