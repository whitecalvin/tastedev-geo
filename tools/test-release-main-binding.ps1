param(
    [switch]$RequireLocalRuntimeEvidence
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$manifestPath = Join-Path $root 'docs\release-main-binding.json'
$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json -Depth 20

if ([string]$manifest.branch_policy.development_branch -cne 'main' -or
    [bool]$manifest.binding.application_build_inputs_changed -or
    [bool]$manifest.binding.rebuild_required -or
    [bool]$manifest.release_evidence) {
    throw 'release main binding policy is invalid'
}

$localBranches = @(& git -C $root for-each-ref '--format=%(refname:short)' refs/heads)
$remoteBranches = @(& git -C $root for-each-ref '--format=%(refname:short)' refs/remotes/origin |
    Where-Object { $_ -ne 'origin' })
if (($localBranches -join ',') -cne 'main' -or ($remoteBranches -join ',') -cne 'origin/main') {
    throw 'repository is not in the declared main-only branch state'
}

$requested = [string]$manifest.binding.requested_main_revision
$consolidated = [string]$manifest.binding.consolidation_revision
$functional = [string]$manifest.binding.functional_source_revision
foreach ($revision in @($functional, $requested, $consolidated)) {
    & git -C $root cat-file -e "$revision`^{commit}"
    if ($LASTEXITCODE -ne 0) { throw "release binding revision is unavailable: $revision" }
}

$requestedTree = (& git -C $root rev-parse "$requested`^{tree}").Trim()
$consolidatedTree = (& git -C $root rev-parse "$consolidated`^{tree}").Trim()
if ($requestedTree -cne $consolidatedTree -or
    $requestedTree -cne [string]$manifest.binding.requested_and_consolidated_tree_sha1) {
    throw 'consolidated main tree does not match the requested main tree'
}

$applicationChanges = @(& git -C $root diff --name-only $functional $requested -- |
    Where-Object {
        $_ -eq 'Cargo.toml' -or $_ -eq 'Cargo.lock' -or $_ -like 'crates/*' -or
        $_ -like 'assets/*' -or $_ -like 'packaging/*'
    })
if ($applicationChanges.Count -ne 0) {
    throw 'application build inputs changed after the functional source revision'
}

foreach ($evidence in @($manifest.functional_evidence)) {
    if ([string]$evidence.storage -eq 'local-preserved' -and -not $RequireLocalRuntimeEvidence) {
        continue
    }
    $path = Join-Path $root ([string]$evidence.path)
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "bound evidence file is unavailable: $($evidence.id)"
    }
    $digest = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($digest -cne [string]$evidence.sha256) {
        throw "bound evidence digest changed: $($evidence.id)"
    }
}

if ($RequireLocalRuntimeEvidence) {
    $wfs = Get-Content -LiteralPath (Join-Path $root $manifest.functional_evidence[0].path) -Raw |
        ConvertFrom-Json -Depth 30
    $wmts = Get-Content -LiteralPath (Join-Path $root $manifest.functional_evidence[1].path) -Raw |
        ConvertFrom-Json -Depth 30
    if ($wfs.official_result.total -ne 183 -or $wfs.official_result.passed -ne 183 -or
        $wfs.official_result.failed -ne 0 -or $wfs.official_result.skipped -ne 0 -or
        -not [bool]$wfs.source_binding.source_unchanged -or
        -not [bool]$wfs.source_binding.binary_unchanged -or
        -not [bool]$wfs.source_binding.harness_bound) {
        throw 'WFS Attempt 31 binding is invalid'
    }
    if ($wmts.official_suite.total -ne 62 -or $wmts.official_suite.passed -ne 62 -or
        $wmts.official_suite.failed -ne 0 -or $wmts.official_suite.skipped -ne 0 -or
        -not [bool]$wmts.binding.source_unchanged -or
        -not [bool]$wmts.binding.binary_unchanged -or
        -not [bool]$wmts.binding.harness_unchanged) {
        throw 'WMTS Attempt 39 binding is invalid'
    }
}

Write-Output 'RELEASE_MAIN_BINDING_GATE=PASS'
