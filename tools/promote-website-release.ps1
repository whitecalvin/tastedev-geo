[CmdletBinding()]
param([switch]$Plan, [switch]$Resume)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$configPath = Join-Path $root 'release.product.json'
$schemaPath = Join-Path $root '..\tools\cross-platform-release\release-product.schema.json'
$configText = Get-Content -LiteralPath $configPath -Raw
if (-not ($configText | Test-Json -SchemaFile $schemaPath)) {
    throw 'release.product.json does not satisfy the shared release schema.'
}
$config = $configText | ConvertFrom-Json -Depth 30
$promotion = $config.websitePromotion
if ($null -eq $promotion -or $promotion.delivery -cne 'local-push') {
    throw 'TasteGeo website promotion must use the local-push delivery contract.'
}
$website = [IO.Path]::GetFullPath((Join-Path $root ([string]$promotion.localRepositoryRelativePath)))
$manifestPath = ([string]$promotion.manifestPath).Replace('\', '/')

function Invoke-Checked {
    param([Parameter(Mandatory = $true)][string]$Command, [Parameter(Mandatory = $true)][string[]]$Arguments)
    $output = & $Command @Arguments 2>&1
    if ($LASTEXITCODE -ne 0) { throw "$Command failed: $($output -join [Environment]::NewLine)" }
    return @($output)
}

function Resolve-ProjectPath {
    param([Parameter(Mandatory = $true)][string]$RelativePath)
    if ([IO.Path]::IsPathRooted($RelativePath)) { throw "Only project-relative paths are allowed: $RelativePath" }
    $resolved = [IO.Path]::GetFullPath((Join-Path $root $RelativePath))
    $prefix = $root.TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if (-not $resolved.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Release path escaped the project root: $RelativePath"
    }
    return $resolved
}

function Get-ReleaseState {
    param([Parameter(Mandatory = $true)][string]$Repository, [Parameter(Mandatory = $true)][string]$Tag)
    $json = & gh.exe release view $Tag --repo $Repository --json tagName,isDraft,isPrerelease,url,publishedAt,assets 2>$null
    if ($LASTEXITCODE -ne 0) { $global:LASTEXITCODE = 0; return $null }
    return (($json -join "`n") | ConvertFrom-Json -Depth 30)
}

Write-Output "TasteGeo website promotion: $($config.github.distributionTag)"
Write-Output "Public distribution: https://github.com/$($config.github.distributionRepository)/releases/tag/$($config.github.distributionTag)"
Write-Output "Website repository: $($config.github.websiteRepository)"
Write-Output "Manifest: $manifestPath"
if ($Plan) {
    Write-Output 'Plan only: no Release, manifest, Git commit, push, or Jenkins deployment was changed.'
    exit 0
}

foreach ($command in @('git.exe', 'gh.exe', 'npm.cmd')) {
    if ($null -eq (Get-Command $command -CommandType Application -ErrorAction SilentlyContinue)) {
        throw "Required command is unavailable: $command"
    }
}
if (-not (Test-Path -LiteralPath (Join-Path $website '.git') -PathType Container)) {
    throw "TasteGeo Web checkout is unavailable: $website"
}
$remote = [string](Invoke-Checked git.exe @('-C', $website, 'remote', 'get-url', 'origin') | Select-Object -First 1)
$expectedRepository = [string](Invoke-Checked gh.exe @(
    'repo', 'view', [string]$config.github.websiteRepository,
    '--json', 'nameWithOwner', '--jq', '.nameWithOwner'
) | Select-Object -First 1)
$remoteRepository = [string](Invoke-Checked gh.exe @(
    'repo', 'view', $remote, '--json', 'nameWithOwner', '--jq', '.nameWithOwner'
) | Select-Object -First 1)
if ($remoteRepository -cne $expectedRepository) {
    throw "TasteGeo Web origin does not match $($config.github.websiteRepository)."
}
$branch = [string](Invoke-Checked git.exe @('-C', $website, 'branch', '--show-current') | Select-Object -First 1)
if ($branch -cne [string]$promotion.branch) {
    throw "TasteGeo Web promotion requires branch $($promotion.branch); current branch is $branch."
}
$websiteChanges = @(Invoke-Checked git.exe @('-C', $website, 'status', '--porcelain', '--untracked-files=all')) |
    Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
$changedPaths = @($websiteChanges | ForEach-Object { $_.Substring(3).Replace('\', '/') })

Invoke-Checked git.exe @('-C', $website, 'fetch', 'origin', [string]$promotion.branch, '--quiet') | Out-Null
$localHead = [string](Invoke-Checked git.exe @('-C', $website, 'rev-parse', 'HEAD') | Select-Object -First 1)
$remoteHead = [string](Invoke-Checked git.exe @('-C', $website, 'rev-parse', "origin/$($promotion.branch)") | Select-Object -First 1)
if ($localHead -cne $remoteHead) {
    & git.exe -C $website merge-base --is-ancestor $remoteHead $localHead
    $remoteIsAncestor = $LASTEXITCODE -eq 0
    $global:LASTEXITCODE = 0
    if (-not $remoteIsAncestor) {
        if ($changedPaths.Count -gt 0) {
            throw 'TasteGeo Web origin changed while local release changes are pending. Reconcile the web branch before resuming.'
        }
        Invoke-Checked git.exe @('-C', $website, 'pull', '--ff-only', 'origin', [string]$promotion.branch) | Out-Null
    }
}

$sourceRelease = Get-ReleaseState -Repository ([string]$config.github.sourceRepository) -Tag ([string]$config.github.sourceTag)
$distributionRelease = Get-ReleaseState -Repository ([string]$config.github.distributionRepository) -Tag ([string]$config.github.distributionTag)
foreach ($release in @($sourceRelease, $distributionRelease)) {
    if ($null -eq $release -or $release.isDraft -or $release.isPrerelease -or
        [string]::IsNullOrWhiteSpace([string]$release.publishedAt)) {
        throw 'Both source and public distribution Releases must be published and stable before website promotion.'
    }
}

$artifactPayload = foreach ($artifact in $config.artifacts) {
    $artifactPath = Resolve-ProjectPath -RelativePath ([string]$artifact.path)
    if (-not (Test-Path -LiteralPath $artifactPath -PathType Leaf)) { throw "Promoted artifact is missing: $artifactPath" }
    $remoteAssets = @($distributionRelease.assets | Where-Object name -CEQ ([string]$artifact.fileName))
    if ($remoteAssets.Count -ne 1 -or $remoteAssets[0].state -ne 'uploaded') {
        throw "Public distribution asset is missing, duplicated, or incomplete: $($artifact.fileName)"
    }
    $localHash = (Get-FileHash -LiteralPath $artifactPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ([string]$remoteAssets[0].digest -cne "sha256:$localHash") {
        throw "Public distribution asset digest differs from the verified local file: $($artifact.fileName)"
    }
    [ordered]@{
        platform = [string]$artifact.platform
        architecture = [string]$artifact.architecture
        fileName = [string]$artifact.fileName
        downloadUrl = [string]$remoteAssets[0].url
        size = [long](Get-Item -LiteralPath $artifactPath).Length
        sha256 = "sha256:$localHash"
        codeSigned = $true
        signaturePublisher = [string]$artifact.signaturePublisher
    }
}
$publishedAt = ([DateTimeOffset]$distributionRelease.publishedAt).ToUniversalTime().ToString(
    "yyyy-MM-dd'T'HH:mm:ss'Z'",
    [Globalization.CultureInfo]::InvariantCulture
)
$payload = [ordered]@{
    productId = [string]$config.product.id
    sourceRepository = [string]$config.github.sourceRepository
    releaseRepository = [string]$config.github.distributionRepository
    tag = [string]$config.github.distributionTag
    version = [string]$config.product.version
    publishedAt = $publishedAt
    releaseUrl = [string]$distributionRelease.url
    documentationUrl = [string]$config.product.documentationUrl
    artifacts = @($artifactPayload)
    releaseNotes = [string]$config.github.title
}

$previousPayload = [Environment]::GetEnvironmentVariable('PRODUCT_RELEASE_EVENT_JSON', 'Process')
try {
    [Environment]::SetEnvironmentVariable('PRODUCT_RELEASE_EVENT_JSON', ($payload | ConvertTo-Json -Depth 30 -Compress), 'Process')
    Push-Location $website
    try {
        Invoke-Checked npm.cmd @('run', 'release:promote') | Write-Output
    }
    finally {
        Pop-Location
    }
}
finally {
    [Environment]::SetEnvironmentVariable('PRODUCT_RELEASE_EVENT_JSON', $previousPayload, 'Process')
}

$websiteChanges = @(Invoke-Checked git.exe @('-C', $website, 'status', '--porcelain', '--untracked-files=all')) |
    Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
$changedPaths = @($websiteChanges | ForEach-Object { $_.Substring(3).Replace('\', '/') })

Push-Location $website
try {
    if ($changedPaths.Count -gt 0) {
        Invoke-Checked npm.cmd @('test') | Write-Output
        Invoke-Checked npm.cmd @('run', 'release:verify') | Write-Output
        Invoke-Checked git.exe @('diff', '--check') | Out-Null
        Invoke-Checked git.exe @('add', '--all') | Out-Null
        Invoke-Checked git.exe @('diff', '--cached', '--check') | Out-Null
        $staged = @(Invoke-Checked git.exe @('diff', '--cached', '--name-only')) |
            Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
        if ($staged.Count -eq 0) {
            throw 'TasteGeo Web reported changes but no release files were staged.'
        }
        Invoke-Checked git.exe @('commit', '-m', "release(tastegeo): promote $($config.github.distributionTag)") | Out-Null
        Invoke-Checked git.exe @('push', 'origin', "HEAD:$($promotion.branch)") | Out-Null
    }
    else {
        Invoke-Checked npm.cmd @('run', 'release:verify') | Write-Output
        Write-Output 'TasteGeo Web 릴리스 정보에 변경된 내용이 없습니다.'
    }
}
finally {
    Pop-Location
}

Write-Output "TasteGeo public distribution verified: $($distributionRelease.url)"
Write-Output "TasteGeo Web promotion pushed for the existing webhook/Jenkins path: $($config.github.websiteRepository)"
