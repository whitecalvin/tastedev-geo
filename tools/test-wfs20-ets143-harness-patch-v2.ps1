[CmdletBinding()]
param(
    [string]$SourceRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repositoryRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$policyPath = Join-Path $repositoryRoot 'docs/ogc-cite-wfs20-143-harness-patch-v2-policy.json'
$policy = Get-Content -LiteralPath $policyPath -Raw -Encoding UTF8 | ConvertFrom-Json
if ($policy.schema_version -ne 1 -or
    $policy.policy_id -cne 'wfs20-1.43-rfc3339-z-dom-import-v2' -or
    $policy.suite -cne 'ets-wfs20' -or
    $policy.suite_version -cne '1.43' -or
    $policy.release_eligible -ne $false) {
    throw 'Harness patch v2 policy identity is invalid'
}

$patchPath = [IO.Path]::GetFullPath((Join-Path $repositoryRoot ([string]$policy.patch_path)))
$boundedRoot = [IO.Path]::GetFullPath($repositoryRoot).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
if (-not $patchPath.StartsWith($boundedRoot, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Harness patch path escaped the repository'
}
$patch = Get-Item -LiteralPath $patchPath -Force
if ($patch.PSIsContainer -or $patch.LinkType -or $patch.Length -le 0) {
    throw 'Harness patch must be a non-empty regular file'
}
$patchDigest = (Get-FileHash -LiteralPath $patch.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
if ($patchDigest -cne [string]$policy.patch_sha256) {
    throw 'Harness patch digest does not match policy'
}

$patchText = Get-Content -LiteralPath $patch.FullName -Raw -Encoding UTF8
$headers = @(Get-Content -LiteralPath $patch.FullName -Encoding UTF8 |
    Where-Object { $_ -match '^\+\+\+ b/(.+)$' } |
    ForEach-Object { $Matches[1] })
$allowed = @($policy.allowed_paths | ForEach-Object { [string]$_ })
if ($headers.Count -ne $allowed.Count -or
    @(Compare-Object ($headers | Sort-Object -CaseSensitive) ($allowed | Sort-Object -CaseSensitive)).Count -ne 0) {
    throw 'Harness patch changes paths outside the allowlist'
}
foreach ($test in @($policy.required_tests)) {
    if ($patchText -notmatch [regex]::Escape('public void ' + [string]$test + '()')) {
        throw 'Harness patch is missing a required regression test'
    }
}
foreach ($required in @(
    'DateTimeFormatter.ISO_OFFSET_DATE_TIME',
    'doc.importNode(gmlProperty, true)',
    'null != nextSibling'
)) {
    if ($patchText -notmatch [regex]::Escape($required)) {
        throw 'Harness patch is missing a required bounded correction'
    }
}

if (-not $SourceRoot) {
    $SourceRoot = Join-Path $repositoryRoot '.runtime/ogc-cite-runner-sources-5014b21-r4/sources/ets-wfs20'
}
$source = Get-Item -LiteralPath $SourceRoot -Force
if (-not $source.PSIsContainer -or $source.LinkType) {
    throw 'Original ETS source must be a real directory'
}
$revision = (& git -C $source.FullName rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $revision -cne [string]$policy.original_revision) {
    throw 'Original ETS revision does not match policy'
}
$tree = (& git -C $source.FullName rev-parse 'HEAD^{tree}').Trim()
if ($LASTEXITCODE -ne 0 -or $tree -cne [string]$policy.original_tree) {
    throw 'Original ETS tree does not match policy'
}
$status = @(& git -C $source.FullName status --porcelain=v1 --untracked-files=all)
if ($LASTEXITCODE -ne 0 -or $status.Count -ne 0) {
    throw 'Original ETS source is not clean'
}
& git -C $source.FullName apply --check $patch.FullName
if ($LASTEXITCODE -ne 0) {
    throw 'Harness patch does not apply to the policy-bound source'
}

[pscustomobject]@{
    schema_version = 1
    policy = 'PASS'
    source_revision = 'PASS'
    patch_digest = 'PASS'
    patch_scope = 'PASS'
    required_tests = @($policy.required_tests).Count
    build_executed = $false
    attempt_16_executed = $false
} | ConvertTo-Json
