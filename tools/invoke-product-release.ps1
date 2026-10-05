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
    (Get-Content -LiteralPath (Join-Path $root 'crates\tastegeo-server\Cargo.toml') -Raw),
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

function Confirm-ReleaseTag {
    param([Parameter(Mandatory = $true)][string]$ExpectedTag)

    while ($true) {
        $confirmation = Read-Host "Continue with ${ExpectedTag}? Type the tag exactly"
        if ($confirmation -ceq $ExpectedTag) { return }

        Write-Output "잘못된 태그를 입력했습니다: '$confirmation'"
        Write-Output "릴리스 후보 태그 '$ExpectedTag'를 정확히 다시 입력하세요."
    }
}

function Assert-ReleaseWhitespace {
    $errors = @()
    foreach ($arguments in @(
        @('-C', $root, 'diff', '--check'),
        @('-C', $root, 'diff', '--cached', '--check')
    )) {
        $output = @(& git.exe @arguments 2>&1)
        $exitCode = $LASTEXITCODE
        $global:LASTEXITCODE = 0
        if ($exitCode -ne 0) { $errors += $output }
    }

    $untracked = @(& git.exe -C $root ls-files --others --exclude-standard 2>&1)
    if ($LASTEXITCODE -ne 0) {
        throw "Could not enumerate untracked release inputs: $($untracked -join [Environment]::NewLine)"
    }
    $global:LASTEXITCODE = 0
    $emptyFile = [IO.Path]::GetTempFileName()
    try {
        foreach ($relativePath in $untracked) {
            $path = Join-Path $root ([string]$relativePath)
            if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { continue }
            $output = @(& git.exe diff --no-index --check -- $emptyFile $path 2>&1)
            $global:LASTEXITCODE = 0
            $whitespaceErrors = @($output | Where-Object {
                $_ -match 'trailing whitespace|space before tab|new blank line at EOF'
            })
            if ($whitespaceErrors.Count -gt 0) { $errors += $whitespaceErrors }
        }
    }
    finally {
        Remove-Item -LiteralPath $emptyFile -Force -ErrorAction SilentlyContinue
    }
    if ($errors.Count -gt 0) {
        throw "Release input whitespace validation failed before tag confirmation:`n$($errors -join [Environment]::NewLine)"
    }
}

function Set-TasteGeoReleaseVersion {
    param(
        [Parameter(Mandatory = $true)][string]$OldVersion,
        [Parameter(Mandatory = $true)][string]$NewVersion,
        [string]$PreviousTag = ''
    )
    if ($OldVersion -ceq $NewVersion) { return }

    $manifestPath = Join-Path $root 'crates\tastegeo-server\Cargo.toml'
    $manifest = Get-Content -LiteralPath $manifestPath -Raw
    $versionPattern = [regex]::new(
        ('(?m)(^version\s*=\s*")' + [regex]::Escape($OldVersion) + '("\s*$)')
    )
    $updatedManifest = $versionPattern.Replace(
        $manifest, ('${1}' + $NewVersion + '${2}'), 1
    )
    if ($updatedManifest -ceq $manifest) { throw 'TasteGeo server version was not updated.' }
    [IO.File]::WriteAllText($manifestPath, $updatedManifest, [Text.UTF8Encoding]::new($false))

    $releaseText = Get-Content -LiteralPath $productConfigPath -Raw
    $updatedReleaseText = $releaseText.Replace($OldVersion, $NewVersion)
    if ($updatedReleaseText -ceq $releaseText) { throw 'TasteGeo release metadata version was not updated.' }
    [IO.File]::WriteAllText($productConfigPath, $updatedReleaseText, [Text.UTF8Encoding]::new($false))

    $notesPath = Join-Path $root "docs\releases\v$NewVersion.md"
    if (-not (Test-Path -LiteralPath $notesPath -PathType Leaf)) {
        [IO.Directory]::CreateDirectory((Split-Path -Parent $notesPath)) | Out-Null
        $commitQueryFailed = $false
        $commits = if ([string]::IsNullOrWhiteSpace($PreviousTag)) {
            @('- 최초 공개 릴리스 준비')
        }
        else {
            $result = @(git.exe -C $root log "$PreviousTag..HEAD" --pretty=format:'- %s' --no-merges)
            $commitQueryFailed = $LASTEXITCODE -ne 0
            $global:LASTEXITCODE = 0
            $result
        }
        if ($commitQueryFailed -or $commits.Count -eq 0) {
            $commits = @('- 사용자 소스 변경 반영')
        }
        $lines = @("# TasteGeo $NewVersion", '', '## 변경 사항', '') + $commits
        $notesText = ($lines -join "`n") + "`n"
        [IO.File]::WriteAllText($notesPath, $notesText, [Text.UTF8Encoding]::new($false))
    }

    Push-Location $root
    try { Invoke-Checked cargo.exe @('metadata', '--format-version', '1') | Out-Null }
    finally { Pop-Location }
}

function Get-TasteGeoReleaseChangeState {
    $workingChanges = Invoke-Checked git.exe @(
        '-C', $root, 'status', '--porcelain', '--untracked-files=all'
    )
    $releaseJson = Invoke-Checked gh.exe @(
        'release', 'list', '--repo', [string]$product.github.sourceRepository,
        '--limit', '100', '--json', 'tagName,isDraft,isPrerelease,publishedAt'
    )
    $semanticReleases = @($releaseJson | ConvertFrom-Json -Depth 20) |
        Where-Object {
            -not $_.isDraft -and -not $_.isPrerelease -and
            [string]$_.tagName -match '^v\d+\.\d+\.\d+$'
        } |
        ForEach-Object {
            [pscustomobject]@{
                Release = $_
                Version = [Version]([string]$_.tagName).Substring(1)
            }
        }
    $latestSemanticRelease = $semanticReleases |
        Sort-Object Version -Descending |
        Select-Object -First 1
    $latest = if ($null -eq $latestSemanticRelease) { $null } else { $latestSemanticRelease.Release }
    if ($null -eq $latest) {
        return [pscustomobject]@{
            HasChanges = $true
            WorkingTreeChanged = -not [string]::IsNullOrWhiteSpace($workingChanges)
            LatestTag = ''
            LatestVersion = $null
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
        LatestVersion = $latestSemanticRelease.Version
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
$candidateVersion = [Version]$version
if (-not $Resume -and $null -ne $changeState.LatestVersion -and
    $candidateVersion -le $changeState.LatestVersion) {
    $candidateVersion = [Version]::new(
        $changeState.LatestVersion.Major,
        $changeState.LatestVersion.Minor,
        $changeState.LatestVersion.Build + 1
    )
}
$candidateVersionText = $candidateVersion.ToString(3)

Write-Output "TasteGeo local signed release: v$candidateVersionText"
Write-Output "Source repository: $($product.github.sourceRepository)"
Write-Output "Deployment repository: $($product.github.distributionRepository)"
Write-Output "Website promotion: $($product.github.websiteRepository)"
Write-Output 'Windows signing: local Azure Authenticode'
Write-Output 'Linux signing: local SSH Ed25519 detached signature'
$windowsCheckpointPath = Join-Path $root "artifacts\reports\windows-release-$version.json"
$unsignedWindowsArtifact = Join-Path $root 'artifacts\release\windows-x86_64\tastegeo-server.exe'
$resumeWindows = $Resume -and (
    (Test-Path -LiteralPath $windowsCheckpointPath -PathType Leaf) -or
    (Test-Path -LiteralPath $unsignedWindowsArtifact -PathType Leaf)
)
$windowsCheckpointToAdvance = $null
$resumeApplicationSourceCommit = $null
if (-not $Plan -and
    $candidateVersionText -ceq $version -and
    (Test-Path -LiteralPath $windowsCheckpointPath -PathType Leaf)) {
    $checkpointCandidate = Get-Content -LiteralPath $windowsCheckpointPath -Raw |
        ConvertFrom-Json -Depth 30
    $changedPaths = @((Invoke-Checked git.exe @(
        '-C', $root, 'status', '--porcelain', '--untracked-files=all'
    )) -split "`r?`n" | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } |
        ForEach-Object { $_.Substring(3).Trim().Replace('\', '/') } | Sort-Object -Unique)
    $safeResumePaths = @(
        'IMPLEMENTATION_STATUS.md',
        'release.windows.json',
        'tools/build-windows-release.ps1',
        'tools/invoke-product-release.ps1',
        'tools/prepare-linux-release.ps1',
        'tools/test-product-release-orchestration.ps1',
        'tools/test-unsigned-native-release-assembly-policy.ps1',
        'tools/write-linux-native-package.ps1',
        'tools/write-windows-native-package.ps1'
    )
    $currentHead = Invoke-Checked git.exe @('-C', $root, 'rev-parse', 'HEAD')
    $windowsConfigHash = (Get-FileHash -LiteralPath (Join-Path $root 'release.windows.json') `
        -Algorithm SHA256).Hash.ToLowerInvariant()
    $checkpointFilesMatch = $true
    foreach ($property in $checkpointCandidate.fileHashes.PSObject.Properties) {
        $checkpointFile = Join-Path $root $property.Name
        if (-not (Test-Path -LiteralPath $checkpointFile -PathType Leaf) -or
            (Get-FileHash -LiteralPath $checkpointFile -Algorithm SHA256).Hash.ToLowerInvariant() -cne
                [string]$property.Value) {
            $checkpointFilesMatch = $false
            break
        }
    }
    $signature = if (Test-Path -LiteralPath $unsignedWindowsArtifact -PathType Leaf) {
        Get-AuthenticodeSignature -LiteralPath $unsignedWindowsArtifact
    } else { $null }
    $signedExecutableIsReusable =
        'artifacts/release/windows-x86_64/tastegeo-server.exe' -in
            @($checkpointCandidate.signedArtifacts) -and
        $null -ne $signature -and
        $signature.Status -eq [System.Management.Automation.SignatureStatus]::Valid -and
        $null -ne $signature.SignerCertificate -and
        $signature.SignerCertificate.Subject.Contains(
            'O=GXSOFT', [StringComparison]::OrdinalIgnoreCase
        ) -and $null -ne $signature.TimeStamperCertificate
    $finalizeConfigRepair = $checkpointCandidate.configSha256 -cne $windowsConfigHash -and
        $changedPaths -contains 'release.windows.json'
    $configMatchesOrHasSafeFinalizeRepair =
        $checkpointCandidate.configSha256 -ceq $windowsConfigHash -or $finalizeConfigRepair
    if ($changedPaths.Count -gt 0 -and
        @($changedPaths | Where-Object { $_ -notin $safeResumePaths }).Count -eq 0 -and
        $checkpointCandidate.productId -ceq 'tastegeo' -and
        $checkpointCandidate.version -ceq $version -and
        $checkpointCandidate.sourceCommit -ceq $currentHead -and
        $configMatchesOrHasSafeFinalizeRepair -and
        $checkpointCandidate.status -in @('signing', 'signed', 'prepared') -and
        $checkpointFilesMatch -and $signedExecutableIsReusable) {
        $resumeWindows = $true
        $windowsCheckpointToAdvance = $checkpointCandidate
        $resumeApplicationSourceCommit = [string]$checkpointCandidate.sourceCommit
        Write-Output 'Windows application inputs are unchanged; the verified signed executable checkpoint will be reused after committing the release-orchestration repair.'
    }
}
if ($Resume -and -not $resumeWindows) {
    Write-Output 'Windows checkpoint is absent; resume will continue from the Windows preparation gate.'
}

if (-not $Resume) {
    Write-Output "Latest published Release: $(if ([string]::IsNullOrWhiteSpace($changeState.LatestTag)) { '(none)' } else { $changeState.LatestTag })"
    Write-Output "Release candidate tag: v$candidateVersionText"
    Write-Output "Changed content: $(if ($changeState.HasChanges) { 'yes' } else { 'no; Force requested' })"
    if ($Plan -and $candidateVersionText -cne $version) {
        Write-Output "Plan would update project versions: $version -> $candidateVersionText"
    }
}

if ($Plan) {
    if ($candidateVersionText -cne $version) {
        Write-Output "Planned Windows package: artifacts/release/windows-x86_64/tastegeo_${candidateVersionText}_windows_x64.zip"
        Write-Output "Planned Windows MSI: artifacts/release/windows-x86_64/tastegeo_${candidateVersionText}_windows_x64.msi"
        Write-Output "Planned Windows NSIS: artifacts/release/windows-x86_64/tastegeo_${candidateVersionText}_windows_x64-setup.exe"
        Write-Output "Planned Linux package: artifacts/release/linux-x86_64/tastedev-geo-${candidateVersionText}-linux-x86_64.tar.gz"
        Write-Output "Planned Linux DEB: artifacts/release/linux-x86_64/tastedev-geo-${candidateVersionText}-linux-x86_64.deb"
        Write-Output "Planned Linux AppImage: artifacts/release/linux-x86_64/tastedev-geo-${candidateVersionText}-linux-x86_64.AppImage"
        Write-Output "Planned source tag: v$candidateVersionText"
        Write-Output "Planned distribution tag: tastegeo-v$candidateVersionText"
        Write-Output 'Plan only: project files must remain unchanged, so version-bound child plans were not run with stale metadata.'
        exit 0
    }
    & (Join-Path $shared 'Prepare-WindowsProductRelease.ps1') `
        -Config (Join-Path $root 'release.windows.json') -Plan
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Windows release plan failed.' }
    & (Join-Path $PSScriptRoot 'prepare-linux-release.ps1') -Plan
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Linux release plan failed.' }
    & (Join-Path $shared 'Publish-ProductWebsitePromotion.ps1') `
        -Config (Join-Path $root 'release.product.json') -Plan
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
if (-not $Resume) {
    Assert-ReleaseWhitespace
    if (-not $Yes) {
        Confirm-ReleaseTag -ExpectedTag "v$candidateVersionText"
    }
}
if (-not $Resume -and $candidateVersionText -cne $version) {
    Set-TasteGeoReleaseVersion `
        -OldVersion $version -NewVersion $candidateVersionText -PreviousTag $changeState.LatestTag
    $version = $candidateVersionText
    $productText = Get-Content -LiteralPath $productConfigPath -Raw
    $product = $productText | ConvertFrom-Json -Depth 30
}

if (-not $Resume -or -not $resumeWindows -or $null -ne $windowsCheckpointToAdvance) {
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
    if ($null -ne $windowsCheckpointToAdvance) {
        $windowsCheckpointToAdvance.sourceCommit = $localHead
        $windowsCheckpointToAdvance.configSha256 = $windowsConfigHash
        $windowsCheckpointToAdvance.updatedAt = [DateTimeOffset]::UtcNow.ToString('o')
        $windowsCheckpointToAdvance | ConvertTo-Json -Depth 30 |
            Set-Content -LiteralPath $windowsCheckpointPath -Encoding utf8NoBOM
        Write-Output "Advanced the verified Windows checkpoint to orchestration-only commit $localHead."
    }
}

$windowsParameters = @{
    Config = Join-Path $root 'release.windows.json'
    Resume = [bool]$resumeWindows
}
& (Join-Path $shared 'Prepare-WindowsProductRelease.ps1') @windowsParameters
if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Windows build/sign/package failed.' }
$linuxParameters = @{ Resume = [bool]$Resume }
if (-not [string]::IsNullOrWhiteSpace($resumeApplicationSourceCommit)) {
    $linuxParameters.BinarySourceRevision = $resumeApplicationSourceCommit
}
& (Join-Path $PSScriptRoot 'prepare-linux-release.ps1') @linuxParameters
if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Linux build/sign/package failed.' }

$releaseRoot = Join-Path $root 'artifacts\release'
$checksumPath = Join-Path $releaseRoot 'SHA256SUMS.txt'
$checksumInputs = @(
    'windows-x86_64\tastegeo-server.exe',
    "windows-x86_64\tastegeo_${version}_windows_x64.zip",
    "windows-x86_64\tastegeo_${version}_windows_x64.msi",
    "windows-x86_64\tastegeo_${version}_windows_x64-setup.exe",
    'windows-x86_64\tastegeo-windows-sbom.cdx.json',
    "linux-x86_64\tastedev-geo-${version}-linux-x86_64.tar.gz",
    "linux-x86_64\tastedev-geo-${version}-linux-x86_64.tar.gz.sig",
    "linux-x86_64\tastedev-geo-${version}-linux-x86_64.deb",
    "linux-x86_64\tastedev-geo-${version}-linux-x86_64.deb.sig",
    "linux-x86_64\tastedev-geo-${version}-linux-x86_64.AppImage",
    "linux-x86_64\tastedev-geo-${version}-linux-x86_64.AppImage.sig",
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
