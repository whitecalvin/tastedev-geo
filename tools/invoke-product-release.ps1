[CmdletBinding()]
param(
    [switch]$Plan,
    [switch]$Publish,
    [switch]$Resume,
    [switch]$Force,
    [switch]$Yes
)

$ErrorActionPreference = 'Stop'
if ($Plan -and ($Publish -or $Resume -or $Force -or $Yes)) {
    throw 'Plan cannot be combined with Publish, Resume, Force, or Yes.'
}
if ($Resume -and -not $Publish) { throw 'Resume requires Publish.' }
if ($Resume -and $Force) { throw 'Resume and Force cannot be combined.' }

$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$shared = [IO.Path]::GetFullPath((Join-Path $root '..\tools\cross-platform-release'))
$productConfigPath = Join-Path $root 'release.product.json'
$productText = Get-Content -LiteralPath $productConfigPath -Raw
if (-not ($productText | Test-Json -SchemaFile (Join-Path $shared 'release-product.schema.json'))) {
    throw 'release.product.json does not satisfy the shared release schema.'
}
$product = $productText | ConvertFrom-Json -Depth 30
$versionMatch = [regex]::Match(
    (Get-Content -LiteralPath (Join-Path $root 'crates\server\Cargo.toml') -Raw),
    '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"'
)
if (-not $versionMatch.Success -or $versionMatch.Groups[1].Value -cne [string]$product.product.version) {
    throw 'TasteGeo server and release.product.json versions do not match.'
}
$version = $versionMatch.Groups[1].Value

function Invoke-Checked {
    param(
        [Parameter(Mandatory = $true)][string]$Command,
        [Parameter(Mandatory = $true)][string[]]$Arguments
    )
    $output = @(& $Command @Arguments 2>&1)
    if ($LASTEXITCODE -ne 0) {
        throw "$Command failed: $($output -join [Environment]::NewLine)"
    }
    return ($output -join [Environment]::NewLine).Trim()
}

function Get-TasteGeoReleaseChangeState {
    $workingChanges = Invoke-Checked git.exe @(
        '-C', $root, 'status', '--porcelain', '--untracked-files=all'
    )
    $releaseJson = Invoke-Checked gh.exe @(
        'release', 'list', '--repo', [string]$product.github.sourceRepository,
        '--limit', '100', '--json', 'tagName,isDraft,isPrerelease,publishedAt'
    )
    $latest = @($releaseJson | ConvertFrom-Json -Depth 20) |
        Where-Object { -not $_.isDraft -and -not $_.isPrerelease } |
        Sort-Object { [DateTimeOffset]$_.publishedAt } -Descending |
        Select-Object -First 1
    if ($null -eq $latest) {
        return [pscustomobject]@{
            HasChanges = $true
            WorkingTreeChanged = -not [string]::IsNullOrWhiteSpace($workingChanges)
            LatestTag = ''
            HeadChanged = $true
        }
    }

    $latestTag = [string]$latest.tagName
    & git.exe -C $root rev-parse --verify --quiet "refs/tags/$latestTag" *> $null
    if ($LASTEXITCODE -ne 0) {
        $global:LASTEXITCODE = 0
        Invoke-Checked git.exe @(
            '-C', $root, 'fetch', 'origin', "refs/tags/${latestTag}:refs/tags/$latestTag", '--quiet'
        ) | Out-Null
    }
    & git.exe -C $root diff --quiet "$latestTag..HEAD" --
    if ($LASTEXITCODE -notin @(0, 1)) {
        throw "Could not compare HEAD with the latest published tag: $latestTag"
    }
    $headChanged = $LASTEXITCODE -eq 1
    $global:LASTEXITCODE = 0
    $workingTreeChanged = -not [string]::IsNullOrWhiteSpace($workingChanges)
    return [pscustomobject]@{
        HasChanges = $workingTreeChanged -or $headChanged
        WorkingTreeChanged = $workingTreeChanged
        LatestTag = $latestTag
        HeadChanged = $headChanged
    }
}

function Initialize-TasteGeoDistributionRepository {
    $repository = [string]$product.github.distributionRepository
    $defaultBranch = Invoke-Checked gh.exe @(
        'repo', 'view', $repository, '--json', 'defaultBranchRef', '--jq', '.defaultBranchRef.name'
    )
    if (-not [string]::IsNullOrWhiteSpace($defaultBranch)) { return }

    $repositoryState = Invoke-Checked gh.exe @('api', "repos/$repository") | ConvertFrom-Json -Depth 20
    $branch = [string]$repositoryState.default_branch
    if ([string]::IsNullOrWhiteSpace($branch)) { $branch = 'main' }
    $readme = @"
# TasteGeo Downloads

This public repository hosts verified TasteGeo release downloads. Release binaries are published as GitHub Release assets.
"@
    $content = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($readme.Replace("`r`n", "`n")))
    Invoke-Checked gh.exe @(
        'api', '--method', 'PUT', "repos/$repository/contents/README.md",
        '-f', 'message=Initialize TasteGeo public release repository',
        '-f', "content=$content", '-f', "branch=$branch"
    ) | Out-Null
    Invoke-Checked gh.exe @(
        'api', '--method', 'PATCH', "repos/$repository", '-f', "default_branch=$branch"
    ) | Out-Null
    $createdBranch = Invoke-Checked gh.exe @(
        'repo', 'view', $repository, '--json', 'defaultBranchRef', '--jq', '.defaultBranchRef.name'
    )
    if ($createdBranch -cne $branch) {
        throw "TasteGeo deployment repository default branch initialization failed: $repository"
    }
    Write-Output "Initialized empty TasteGeo deployment repository: $repository ($branch)"
}

Write-Output "TasteGeo local signed release: v$version"
Write-Output "Source repository: $($product.github.sourceRepository)"
Write-Output "Deployment repository: $($product.github.distributionRepository)"
Write-Output "Website promotion: $($product.github.websiteRepository)"
Write-Output 'Windows signing: local Azure Authenticode'
Write-Output 'Linux signing: local SSH Ed25519 detached signature'

foreach ($command in @('git.exe', 'gh.exe')) {
    if ($null -eq (Get-Command $command -CommandType Application -ErrorAction SilentlyContinue)) {
        throw "Required command is unavailable: $command"
    }
}

$changeState = if ($Resume) { $null } else { Get-TasteGeoReleaseChangeState }
if (-not $Resume -and -not $Force -and -not $changeState.HasChanges) {
    Write-Output '릴리스할 수정된 내용이 없습니다.'
    exit 0
}
$windowsCheckpointPath = Join-Path $root "artifacts\reports\windows-release-$version.json"
$unsignedWindowsArtifact = Join-Path $root 'artifacts\release\windows-x86_64\tastegeo-server.exe'
$resumeWindows = $Resume -and (
    (Test-Path -LiteralPath $windowsCheckpointPath -PathType Leaf) -or
    (Test-Path -LiteralPath $unsignedWindowsArtifact -PathType Leaf)
)
if ($Resume -and -not $resumeWindows) {
    Write-Output 'Windows checkpoint is absent; resume will continue from the Windows preparation gate.'
}

if (-not $Resume) {
    Write-Output "Latest published Release: $(if ([string]::IsNullOrWhiteSpace($changeState.LatestTag)) { '(none)' } else { $changeState.LatestTag })"
    Write-Output "Changed content: $(if ($changeState.HasChanges) { 'yes' } else { 'no; Force requested' })"
}

if ($Plan) {
    & (Join-Path $shared 'Prepare-WindowsProductRelease.ps1') `
        -Config (Join-Path $root 'release.windows.json') -Plan
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Windows release plan failed.' }
    & (Join-Path $PSScriptRoot 'prepare-linux-release.ps1') -Plan
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Linux release plan failed.' }
    & (Join-Path $PSScriptRoot 'promote-website-release.ps1') -Plan
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo website promotion plan failed.' }
    & (Join-Path $shared 'Test-ProductReleaseReadiness.ps1') `
        -Config (Join-Path $root 'release.readiness.json') -Plan
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo readiness plan failed.' }
    $distributionExists = $false
    if ($null -ne (Get-Command gh.exe -CommandType Application -ErrorAction SilentlyContinue)) {
        & gh.exe repo view ([string]$product.github.distributionRepository) --json nameWithOwner *> $null
        $distributionExists = $LASTEXITCODE -eq 0
        $global:LASTEXITCODE = 0
    }
    Write-Output "Deployment repository exists: $distributionExists"
    Write-Output 'Plan only: no build, signing, package, Git, GitHub, or website state was changed.'
    exit 0
}

foreach ($repository in @(
    [string]$product.github.sourceRepository,
    [string]$product.github.distributionRepository,
    [string]$product.github.websiteRepository
)) {
    & gh.exe repo view $repository --json nameWithOwner *> $null
    if ($LASTEXITCODE -ne 0) {
        $global:LASTEXITCODE = 0
        throw "Required GitHub repository is unavailable: $repository. No build or signing was started."
    }
}
if ((& git -C $root config --get gpg.format | Out-String).Trim() -cne 'ssh') {
    throw 'TasteGeo Git tag signing must use the same SSH format as TASTEMAIL.'
}
$gitSigningKey = (& git -C $root config --get user.signingkey | Out-String).Trim()
if ([string]::IsNullOrWhiteSpace($gitSigningKey) -or
    -not (Test-Path -LiteralPath $gitSigningKey -PathType Leaf)) {
    throw 'TasteGeo Git SSH signing public key is not configured or is unavailable.'
}

if (-not $Resume -or -not $resumeWindows) {
    Invoke-Checked git.exe @('-C', $root, 'add', '--all') | Out-Null
    Invoke-Checked git.exe @('-C', $root, 'diff', '--cached', '--check') | Out-Null
    $stagedFiles = Invoke-Checked git.exe @('-C', $root, 'diff', '--cached', '--name-only')
    if (-not [string]::IsNullOrWhiteSpace($stagedFiles)) {
        Invoke-Checked git.exe @(
            '-C', $root, 'commit', '-m', "release: prepare TasteGeo v$version [skip ci]"
        ) | Out-Null
    }
    $remainingChanges = Invoke-Checked git.exe @(
        '-C', $root, 'status', '--porcelain', '--untracked-files=all'
    )
    if (-not [string]::IsNullOrWhiteSpace($remainingChanges)) {
        throw 'TasteGeo release commit did not produce a clean working tree.'
    }
    Invoke-Checked git.exe @('-C', $root, 'fetch', 'origin', [string]$product.git.releaseBranch, '--quiet') | Out-Null
    $localHead = Invoke-Checked git.exe @('-C', $root, 'rev-parse', 'HEAD')
    $remoteHead = Invoke-Checked git.exe @('-C', $root, 'rev-parse', "origin/$($product.git.releaseBranch)")
    if ($localHead -cne $remoteHead) {
        Invoke-Checked git.exe @('-C', $root, 'push', 'origin', [string]$product.git.releaseBranch) | Out-Null
    }
}

$windowsParameters = @{
    Config = Join-Path $root 'release.windows.json'
    Resume = [bool]$resumeWindows
}
& (Join-Path $shared 'Prepare-WindowsProductRelease.ps1') @windowsParameters
if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Windows build/sign/package failed.' }
& (Join-Path $PSScriptRoot 'prepare-linux-release.ps1') -Resume:$Resume
if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Linux build/sign/package failed.' }

$releaseRoot = Join-Path $root 'artifacts\release'
$checksumPath = Join-Path $releaseRoot 'SHA256SUMS.txt'
$checksumInputs = @(
    'windows-x86_64\tastegeo-server.exe',
    "windows-x86_64\tastegeo_${version}_windows_x64.zip",
    'windows-x86_64\tastegeo-windows-sbom.cdx.json',
    "linux-x86_64\tastegeo_${version}_linux_x86_64.tar.gz",
    "linux-x86_64\tastegeo_${version}_linux_x86_64.tar.gz.sig",
    'linux-x86_64\tastegeo-linux-sbom.cdx.json'
)
$checksumInputs | ForEach-Object {
    $path = Join-Path $releaseRoot $_
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "TasteGeo release asset is missing: $path" }
    "{0}  {1}" -f (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant(), $_.Replace('\', '/')
} | Set-Content -LiteralPath $checksumPath -Encoding ascii

$sourceTag = [string]$product.github.sourceTag
& git.exe -C $root rev-parse --verify --quiet "refs/tags/$sourceTag" *> $null
$resumePublication = $Resume -and $LASTEXITCODE -eq 0
$global:LASTEXITCODE = 0
$releaseParameters = @{
    Config = $productConfigPath
    Publish = [bool]$Publish
    Resume = [bool]$resumePublication
    Force = [bool]$Force
    Yes = [bool]($Yes -or $Resume)
}
Initialize-TasteGeoDistributionRepository
& (Join-Path $shared 'Publish-ProductRelease.ps1') @releaseParameters
if ($LASTEXITCODE -ne 0) { throw 'TasteGeo GitHub release publication failed.' }
if ($Publish) {
    & (Join-Path $PSScriptRoot 'promote-website-release.ps1') -Resume:$resumePublication
    if ($LASTEXITCODE -ne 0) {
        throw 'TasteGeo GitHub releases are published, but tastegeo-web promotion failed. Resume the same release after correcting only the website promotion input.'
    }
}
