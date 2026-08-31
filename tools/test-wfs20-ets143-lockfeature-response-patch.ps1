param()

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$rust = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$policyPath = Join-Path $rust 'docs\ogc-cite-wfs20-143-lockfeature-response-patch-policy.json'
$patchPath = Join-Path $rust 'tools\ogc-cite-patches\wfs20-1.43\lockfeature-response-node.patch'
$basePatchPath = Join-Path $rust 'tools\ogc-cite-patches\wfs20-1.43\timeutils-rfc3339-z-dom-import.patch'
$output = Join-Path $rust '.runtime\ogc-cite-harness-patches\wfs20-1.43-rfc3339-dom-lock-v3'
$manifestPath = Join-Path $output 'wfs20-1.43-rfc3339-patch-manifest.json'

function Get-Sha256([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

$policy = Get-Content -LiteralPath $policyPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16
$manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16

if ([string]$policy.policy_id -cne 'wfs20-1.43-rfc3339-dom-lock-response-v3' -or
    [string]$policy.original_revision -cne '843c9f358d32cd5ef92c0dd5bbb6ff6c08f6092a' -or
    [string]$policy.original_tree -cne 'd91e4d58c3ae92407eb09e00bc275446ba51c513' -or
    [bool]$policy.release_eligible -or [bool]$policy.attempt_18_executed) {
    throw 'WFS 2.0 ETS LockFeature patch policy identity is invalid'
}
if ((Get-Sha256 $patchPath) -cne [string]$policy.patch_sha256 -or
    (Get-Sha256 $basePatchPath) -cne [string]$policy.base_patch_sha256) {
    throw 'WFS 2.0 ETS LockFeature patch bytes do not match policy'
}

$patch = Get-Content -LiteralPath $patchPath -Raw -Encoding UTF8
$removed = "-`t`tElement featureColl = (Element) this.rspEntity.getElementsByTagNameNS(Namespaces.WFS, WFS2.FEATURE_COLLECTION)"
$added = "+`t`tElement featureColl = (Element) this.rspEntity.getElementsByTagNameNS(Namespaces.WFS, WFS2.LOCK_FEATURE_RSP)"
if (-not $patch.Contains($removed, [StringComparison]::Ordinal) -or
    -not $patch.Contains($added, [StringComparison]::Ordinal) -or
    @($patch -split "`n" | Where-Object { $_ -match '^[+-][^+-]' }).Count -ne 2) {
    throw 'WFS 2.0 ETS LockFeature patch is not the approved one-line replacement'
}

if ([string]$manifest.validation -cne 'PASS' -or
    [string]$manifest.policy_id -cne [string]$policy.policy_id -or
    [string]$manifest.policy_sha256 -cne ('sha256:' + (Get-Sha256 $policyPath)) -or
    [string]$manifest.original.revision -cne [string]$policy.original_revision -or
    [string]$manifest.original.git_tree -cne [string]$policy.original_tree -or
    [string]$manifest.original.archive_sha256 -cne ('sha256:' + [string]$policy.original_archive_sha256) -or
    [string]$manifest.original.source_tree_sha256 -cne ('sha256:' + [string]$policy.original_source_tree_sha256) -or
    [string]$manifest.patch.sha256 -cne ('sha256:' + [string]$policy.patch_sha256) -or
    [string]$manifest.patch.base_sha256 -cne ('sha256:' + [string]$policy.base_patch_sha256) -or
    [int]$manifest.build.invocation_count -ne 1 -or
    [int]$manifest.build.tests.failures -ne 0 -or
    [int]$manifest.build.tests.errors -ne 0 -or
    [int]$manifest.build.tests.skipped -ne 0 -or
    [bool]$manifest.release_eligible -or [bool]$manifest.attempt_18_executed) {
    throw 'WFS 2.0 ETS LockFeature patch manifest is invalid'
}

$artifactPath = Join-Path $output ([string]$manifest.build.artifact)
$artifact = Get-Item -LiteralPath $artifactPath -Force
if ($artifact.LinkType -or $artifact.Length -ne [long]$manifest.build.artifact_bytes -or
    ('sha256:' + (Get-Sha256 $artifact.FullName)) -cne [string]$manifest.build.artifact_sha256) {
    throw 'WFS 2.0 ETS LockFeature artifact digest is invalid'
}
$entries = @(& jar tf $artifact.FullName 2>&1)
if ($LASTEXITCODE -ne 0) { throw 'WFS 2.0 ETS LockFeature artifact cannot be inspected' }
foreach ($entry in @($policy.required_artifact_entries)) {
    if ($entries -cnotcontains [string]$entry) {
        throw "WFS 2.0 ETS LockFeature artifact omits: $entry"
    }
}

$patchedSource = Join-Path $output `
    'patched-source\src\main\java\org\opengis\cite\iso19142\locking\LockFeatureTests.java'
$source = Get-Content -LiteralPath $patchedSource -Raw -Encoding UTF8
if (-not $source.Contains($added.Substring(1), [StringComparison]::Ordinal) -or
    $source.Contains($removed.Substring(1), [StringComparison]::Ordinal)) {
    throw 'WFS 2.0 ETS patched source does not contain the exact response-node correction'
}

& (Join-Path $rust 'tools\build-wfs20-ets143-rfc3339-patch.ps1') -SelfTest `
    -PolicyPath $policyPath | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'WFS 2.0 ETS patch builder self-test failed' }

Write-Output 'WFS20_ETS143_LOCKFEATURE_PATCH=PASS'
Write-Output 'BUILD_INVOCATIONS=1'
Write-Output 'ATTEMPT18_EXECUTED=FALSE'
