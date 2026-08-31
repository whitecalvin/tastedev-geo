[CmdletBinding()]
param(
    [switch]$Apply,
    [switch]$SelfTest,
    [switch]$AllowDependencyDownload,
    [string]$SourceRoot,
    [string]$OutputRoot,
    [string]$MavenPath,
    [string]$MavenRepository,
    [string]$PolicyPath
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$repositoryRoot = Split-Path -Parent $scriptRoot
if (-not $PolicyPath) {
    $PolicyPath = Join-Path $repositoryRoot 'docs/ogc-cite-wfs20-143-rfc3339-patch-policy.json'
}
$policyPath = [IO.Path]::GetFullPath($PolicyPath)
$boundedRepositoryRoot = [IO.Path]::GetFullPath($repositoryRoot).
    TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
if (-not $policyPath.StartsWith($boundedRepositoryRoot, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Patch policy path escaped the repository'
}

function Get-RegularFile([string]$Path, [string]$Label) {
    $item = Get-Item -LiteralPath $Path -Force
    if (-not $item.PSIsContainer -and -not $item.LinkType -and $item.Length -gt 0) {
        return $item
    }
    throw "$Label must be a non-empty regular file"
}

function Get-Sha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Resolve-BoundedPath([string]$Root, [string]$RelativePath) {
    if ([IO.Path]::IsPathRooted($RelativePath) -or $RelativePath -match '(^|[\\/])\.\.([\\/]|$)') {
        throw 'Policy contains an unsafe relative path'
    }
    $resolvedRoot = [IO.Path]::GetFullPath($Root).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $resolved = [IO.Path]::GetFullPath((Join-Path $Root $RelativePath))
    if (-not $resolved.StartsWith($resolvedRoot, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Resolved path escaped its root'
    }
    return $resolved
}

function Write-JsonCreateNew([object]$Value, [string]$Path) {
    $json = (($Value | ConvertTo-Json -Depth 12) -replace "`r", '') + "`n"
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes($json)
    $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
    try {
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    }
    finally {
        $stream.Dispose()
    }
}

function Get-SourceTreeDigest([string]$Root) {
    $rootPath = [IO.Path]::GetFullPath($Root).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $gitPath = $rootPath + '.git' + [IO.Path]::DirectorySeparatorChar
    $files = @(Get-ChildItem -LiteralPath $Root -Recurse -Force -File |
        Where-Object {
            -not $_.LinkType -and
            -not $_.FullName.StartsWith($gitPath, [StringComparison]::OrdinalIgnoreCase) -and
            $_.FullName -notmatch '[\\/]target[\\/]'
        } |
        Sort-Object { $_.FullName.Substring($rootPath.Length).Replace('\\', '/') } -CaseSensitive)
    if ($files.Count -le 0 -or $files.Count -gt 10000) {
        throw 'Source tree file cardinality is invalid'
    }
    $hash = [Security.Cryptography.IncrementalHash]::CreateHash([Security.Cryptography.HashAlgorithmName]::SHA256)
    try {
        foreach ($file in $files) {
            $relative = $file.FullName.Substring($rootPath.Length).Replace('\\', '/')
            $prefix = [Text.UTF8Encoding]::new($false).GetBytes($relative + [char]0 + $file.Length + [char]0)
            $hash.AppendData($prefix)
            $stream = [IO.File]::OpenRead($file.FullName)
            try {
                $buffer = [byte[]]::new(65536)
                while (($count = $stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
                    $hash.AppendData($buffer, 0, $count)
                }
            }
            finally {
                $stream.Dispose()
            }
            $hash.AppendData([byte[]]@(0))
        }
        return ([Convert]::ToHexString($hash.GetHashAndReset())).ToLowerInvariant()
    }
    finally {
        $hash.Dispose()
    }
}

function Invoke-Git([string]$WorkingDirectory, [string[]]$Arguments) {
    $result = & git -C $WorkingDirectory @Arguments 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "Git command failed: $($Arguments[0])"
    }
    return @($result)
}

$policyFile = Get-RegularFile $policyPath 'Patch policy'
$policyDigest = Get-Sha256 $policyFile.FullName
$policy = Get-Content -LiteralPath $policyFile.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
if ($policy.schema_version -ne 1 -or
    [string]$policy.policy_id -cnotin @(
        'wfs20-1.43-rfc3339-z-v1',
        'wfs20-1.43-rfc3339-z-dom-import-v2',
        'wfs20-1.43-rfc3339-dom-lock-response-v3'
    ) -or
    $policy.suite -cne 'ets-wfs20' -or $policy.suite_version -cne '1.43' -or
    $policy.release_eligible -ne $false) {
    throw 'Patch policy identity is invalid'
}
if ([string]$policy.original_revision -notmatch '^[0-9a-f]{40}$' -or
    [string]$policy.original_tree -notmatch '^[0-9a-f]{40}$' -or
    [string]$policy.original_archive_sha256 -notmatch '^[0-9a-f]{64}$' -or
    [string]$policy.original_source_tree_sha256 -notmatch '^[0-9a-f]{64}$' -or
    [string]$policy.patch_sha256 -notmatch '^[0-9a-f]{64}$') {
    throw 'Patch policy digest identity is invalid'
}

$patchPath = Resolve-BoundedPath $repositoryRoot ([string]$policy.patch_path)
$patchFile = Get-RegularFile $patchPath 'Patch'
if ((Get-Sha256 $patchFile.FullName) -cne [string]$policy.patch_sha256) {
    throw 'Patch digest does not match policy'
}

$patchHeaders = @(Get-Content -LiteralPath $patchFile.FullName -Encoding UTF8 |
    Where-Object { $_ -match '^\+\+\+ b/(.+)$' } |
    ForEach-Object { $Matches[1] })
$allowedPaths = @($policy.allowed_paths | ForEach-Object { [string]$_ })
if ($patchHeaders.Count -ne $allowedPaths.Count -or
    @(Compare-Object ($patchHeaders | Sort-Object -CaseSensitive) ($allowedPaths | Sort-Object -CaseSensitive)).Count -ne 0) {
    throw 'Patch changes paths outside the allowlist'
}
$patchText = Get-Content -LiteralPath $patchFile.FullName -Raw -Encoding UTF8
$isV3 = [string]$policy.policy_id -ceq 'wfs20-1.43-rfc3339-dom-lock-response-v3'
$basePatchFile = $null
$basePatchText = ''
if ($isV3) {
    if ([string]$policy.base_patch_sha256 -notmatch '^[0-9a-f]{64}$') {
        throw 'Base patch digest identity is invalid'
    }
    $basePatchPath = Resolve-BoundedPath $repositoryRoot ([string]$policy.base_patch_path)
    $basePatchFile = Get-RegularFile $basePatchPath 'Base patch'
    if ((Get-Sha256 $basePatchFile.FullName) -cne [string]$policy.base_patch_sha256) {
        throw 'Base patch digest does not match policy'
    }
    $basePatchText = Get-Content -LiteralPath $basePatchFile.FullName -Raw -Encoding UTF8
}
$cumulativePatchText = $basePatchText + $patchText
if ($cumulativePatchText -notmatch [regex]::Escape("+`t`tDateTimeFormatter dateTimeFormatter = DateTimeFormatter.ISO_OFFSET_DATE_TIME;") -or
    $cumulativePatchText -match [regex]::Escape("+`t`tDateTimeFormatter dateTimeFormatter = DateTimeFormatter.ofPattern")) {
    throw 'Patch does not contain the bounded formatter correction'
}
$isV2 = [string]$policy.policy_id -ceq 'wfs20-1.43-rfc3339-z-dom-import-v2'
$hasDomCorrections = $isV2 -or $isV3
if ($hasDomCorrections -and ($cumulativePatchText -notmatch [regex]::Escape('doc.importNode(gmlProperty, true)') -or
        $cumulativePatchText -notmatch [regex]::Escape('null != nextSibling'))) {
    throw 'Patch v2 does not contain the bounded DOM corrections'
}
if ($isV3 -and ($patchText -notmatch [regex]::Escape('+`t`tElement featureColl = (Element) this.rspEntity.getElementsByTagNameNS(Namespaces.WFS, WFS2.LOCK_FEATURE_RSP)'.Replace('`t', "`t")) -or
        $patchText -notmatch [regex]::Escape('-`t`tElement featureColl = (Element) this.rspEntity.getElementsByTagNameNS(Namespaces.WFS, WFS2.FEATURE_COLLECTION)'.Replace('`t', "`t")))) {
    throw 'Patch v3 does not contain the exact LockFeature response-node correction'
}
foreach ($testName in @($policy.required_tests)) {
    if ($cumulativePatchText -notmatch [regex]::Escape('public void ' + [string]$testName + '()')) {
        throw 'Patch is missing a required regression test'
    }
}

if (-not $SourceRoot) {
    $SourceRoot = Join-Path $repositoryRoot '.runtime/ogc-cite-runner-sources-5014b21-r4/sources/ets-wfs20'
}
$sourceDirectory = Get-Item -LiteralPath $SourceRoot -Force
if (-not $sourceDirectory.PSIsContainer -or $sourceDirectory.LinkType) {
    throw 'Original ETS source must be a real directory'
}
$revisionOutput = @(Invoke-Git $sourceDirectory.FullName @('rev-parse', 'HEAD'))
$treeOutput = @(Invoke-Git $sourceDirectory.FullName @('rev-parse', 'HEAD^{tree}'))
$revision = $revisionOutput[0].Trim()
$tree = $treeOutput[0].Trim()
$status = @(Invoke-Git $sourceDirectory.FullName @('status', '--porcelain=v1', '--untracked-files=all'))
if ($revision -cne [string]$policy.original_revision -or $tree -cne [string]$policy.original_tree) {
    throw 'Original ETS revision or tree does not match policy'
}
if ($status.Count -ne 0) {
    throw 'Original ETS source is not clean'
}
& git -C $sourceDirectory.FullName apply --check $patchFile.FullName
if ($LASTEXITCODE -ne 0) {
    throw 'Patch does not apply to the policy-bound source'
}

if ($SelfTest) {
    [pscustomobject]@{
        schema_version = 1
        policy = 'PASS'
        original_source = 'PASS'
        patch_digest = 'PASS'
        patch_scope = 'PASS'
        base_patch_bound = (-not $isV3 -or $null -ne $basePatchFile)
        required_tests = @($policy.required_tests).Count
        build_executed = $false
    } | ConvertTo-Json
    exit 0
}
if (-not $Apply) {
    throw 'Use -SelfTest for static verification or -Apply for the one authorized build'
}

if (-not $OutputRoot) {
    $outputName = if ($isV3) {
        'wfs20-1.43-rfc3339-dom-lock-v3'
    } elseif ($isV2) {
        'wfs20-1.43-rfc3339-dom-v2'
    } else {
        'wfs20-1.43-rfc3339-v1'
    }
    $OutputRoot = Join-Path $repositoryRoot ".runtime/ogc-cite-harness-patches/$outputName"
}
$outputPath = [IO.Path]::GetFullPath($OutputRoot)
if (Test-Path -LiteralPath $outputPath) {
    throw 'Output already exists; refusing to overwrite or repeat the build'
}
$outputParent = Split-Path -Parent $outputPath
if (-not (Test-Path -LiteralPath $outputParent -PathType Container)) {
    New-Item -ItemType Directory -Path $outputParent | Out-Null
}
$staging = Join-Path $outputParent ('.wfs20-143-patch-staging-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $staging | Out-Null
$published = $false

try {
    if (-not $MavenPath) {
        $MavenPath = Join-Path $repositoryRoot '.runtime/ogc-cite-toolchain-3.9.11-r1/tools/apache-maven-3.9.11/bin/mvn.cmd'
    }
    if (-not $MavenRepository) {
        $MavenRepository = Join-Path $env:USERPROFILE '.m2/repository'
    }
    $mavenFile = Get-RegularFile $MavenPath 'Pinned Maven executable'
    $mavenRepositoryItem = Get-Item -LiteralPath $MavenRepository -Force
    if (-not $mavenRepositoryItem.PSIsContainer -or $mavenRepositoryItem.LinkType) {
        throw 'Pinned Maven repository must be a real directory'
    }
    $mavenVersionOutput = @(& $mavenFile.FullName --version 2>&1)
    if ($LASTEXITCODE -ne 0 -or ($mavenVersionOutput -join "`n") -notmatch ('Apache Maven ' + [regex]::Escape([string]$policy.maven_version))) {
        throw 'Pinned Maven version does not match policy'
    }
    $javaVersionOutput = @(& java -version 2>&1)
    if ($LASTEXITCODE -ne 0 -or ($javaVersionOutput -join "`n") -notmatch 'version "(?<major>[0-9]+)') {
        throw 'Java version could not be verified'
    }
    $javaMajor = [int]$Matches.major
    if ($javaMajor -lt [int]$policy.minimum_java_major) {
        throw 'Java version is below the policy minimum'
    }

    $archivePath = Join-Path $staging 'original-ets-wfs20-1.43.tar'
    & git -C $sourceDirectory.FullName archive --format=tar --output=$archivePath $revision
    if ($LASTEXITCODE -ne 0) {
        throw 'Could not archive the original ETS revision'
    }
    $archiveFile = Get-RegularFile $archivePath 'Original source archive'
    $originalArchiveDigest = Get-Sha256 $archiveFile.FullName
    if ($originalArchiveDigest -cne [string]$policy.original_archive_sha256) {
        throw 'Original ETS archive digest does not match policy'
    }

    $patchedSource = Join-Path $staging 'patched-source'
    & git -c core.longpaths=true clone --quiet --no-hardlinks --no-checkout $sourceDirectory.FullName $patchedSource
    if ($LASTEXITCODE -ne 0) {
        throw 'Could not create the isolated original ETS clone'
    }
    & git -C $patchedSource -c core.longpaths=true checkout --quiet --detach $revision
    if ($LASTEXITCODE -ne 0 -or (git -C $patchedSource rev-parse HEAD).Trim() -cne $revision -or
        (git -C $patchedSource rev-parse 'HEAD^{tree}').Trim() -cne $tree) {
        throw 'Isolated ETS clone does not match the policy-bound revision'
    }
    $isolatedStatus = @(git -C $patchedSource -c core.longpaths=true status --porcelain=v1 --untracked-files=all)
    if ($LASTEXITCODE -ne 0 -or $isolatedStatus.Count -ne 0) {
        throw 'Isolated ETS clone checkout is incomplete or dirty'
    }
    $originalSourceDigest = Get-SourceTreeDigest $patchedSource
    if ($originalSourceDigest -cne [string]$policy.original_source_tree_sha256) {
        throw 'Original ETS source tree digest does not match policy'
    }
    $previousGitCeiling = $env:GIT_CEILING_DIRECTORIES
    try {
        # The extracted source sits below the Rust worktree. Prevent Git from
        # discovering that parent repository so the patch can only affect this copy.
        $env:GIT_CEILING_DIRECTORIES = [IO.Path]::GetFullPath($repositoryRoot)
        Push-Location $patchedSource
        try {
            if ($isV3) {
                & git apply $basePatchFile.FullName
                if ($LASTEXITCODE -ne 0) {
                    throw 'Could not apply the policy-bound base patch'
                }
            }
            & git apply $patchFile.FullName
            if ($LASTEXITCODE -ne 0) {
                throw 'Could not apply the policy-bound patch'
            }
            & git apply --reverse --check $patchFile.FullName
            if ($LASTEXITCODE -ne 0) {
                throw 'Patched source does not exactly contain the policy-bound diff'
            }
        }
        finally {
            Pop-Location
        }
    }
    finally {
        $env:GIT_CEILING_DIRECTORIES = $previousGitCeiling
    }
    $patchedSourceDigest = Get-SourceTreeDigest $patchedSource
    if ($patchedSourceDigest -ceq $originalSourceDigest) {
        throw 'Patched source digest did not change'
    }
    $publishedPatchName = if ($isV2) {
        'timeutils-rfc3339-z-dom-import.patch'
    } elseif ($isV3) {
        'lockfeature-response-node.patch'
    } else {
        'timeutils-rfc3339-z.patch'
    }
    Copy-Item -LiteralPath $patchFile.FullName -Destination (Join-Path $staging $publishedPatchName)
    if ($isV3) {
        Copy-Item -LiteralPath $basePatchFile.FullName -Destination `
            (Join-Path $staging 'timeutils-rfc3339-z-dom-import.patch')
    }

    $buildLog = Join-Path $staging 'maven-build.log'
    Push-Location $patchedSource
    try {
        $mavenArguments = @(
            '-B',
            '-ntp',
            "-Dmaven.repo.local=$($mavenRepositoryItem.FullName)",
            '-DskipTests=false',
            $(if ($hasDomCorrections) {
                '-Dtest=org.opengis.cite.iso19142.util.VerifyTimeUtils,org.opengis.cite.iso19142.util.VerifyWFSMessage'
            } else {
                '-Dtest=org.opengis.cite.iso19142.util.VerifyTimeUtils'
            }),
            'clean',
            'package'
        )
        if (-not $AllowDependencyDownload) {
            $mavenArguments = @('-o') + $mavenArguments
        }
        $buildOutput = @(& $mavenFile.FullName @mavenArguments 2>&1)
        $buildOutput | Set-Content -LiteralPath $buildLog -Encoding UTF8
        $buildExitCode = $LASTEXITCODE
    }
    finally {
        Pop-Location
    }
    if ($buildExitCode -ne 0) {
        throw 'Patched ETS Maven build failed; inspect the preserved staging log'
    }

    $reportClasses = @('org.opengis.cite.iso19142.util.VerifyTimeUtils')
    if ($hasDomCorrections) { $reportClasses += 'org.opengis.cite.iso19142.util.VerifyWFSMessage' }
    $testCases = [Collections.Generic.List[string]]::new()
    $testTotal = 0
    foreach ($reportClass in $reportClasses) {
        $reportPath = Join-Path $patchedSource "target/surefire-reports/TEST-$reportClass.xml"
        $reportFile = Get-RegularFile $reportPath "$reportClass test report"
        [xml]$report = Get-Content -LiteralPath $reportFile.FullName -Raw -Encoding UTF8
        $suite = $report.testsuite
        if ([int]$suite.tests -le 0 -or [int]$suite.failures -ne 0 -or
            [int]$suite.errors -ne 0 -or [int]$suite.skipped -ne 0) {
            throw "$reportClass regression test report is not clean"
        }
        $testTotal += [int]$suite.tests
        @($suite.testcase | ForEach-Object { [string]$_.name }) |
            ForEach-Object { $testCases.Add($_) }
    }
    if ($testTotal -lt 10) { throw 'Patched ETS regression test cardinality is invalid' }
    foreach ($testName in @($policy.required_tests)) {
        if ($testCases -cnotcontains [string]$testName) {
            throw 'A required regression test did not execute'
        }
    }

    $artifactPath = Resolve-BoundedPath $patchedSource ([string]$policy.artifact_path)
    $artifactFile = Get-RegularFile $artifactPath 'Patched ETS AIO artifact'
    $artifactDigest = Get-Sha256 $artifactFile.FullName
    $jarEntries = @(& jar tf $artifactFile.FullName 2>&1)
    $requiredArtifactEntries = if ($null -ne $policy.required_artifact_entries) {
        @($policy.required_artifact_entries)
    } else {
        @('org/opengis/cite/iso19142/util/TimeUtils.class')
        if ($hasDomCorrections) {
            @('org/opengis/cite/iso19142/util/WFSMessage.class')
        }
    }
    $missingArtifactEntries = @($requiredArtifactEntries | Where-Object {
            $jarEntries -cnotcontains [string]$_
        })
    if ($LASTEXITCODE -ne 0 -or $missingArtifactEntries.Count -ne 0) {
        throw 'Patched ETS artifact does not contain the required patched classes'
    }
    $artifactCopy = Join-Path $staging $artifactFile.Name
    Copy-Item -LiteralPath $artifactFile.FullName -Destination $artifactCopy
    if ((Get-Sha256 $artifactCopy) -cne $artifactDigest) {
        throw 'Copied build artifact digest changed'
    }

    $manifest = [ordered]@{
        schema_version = 1
        evidence_type = 'digest-bound-harness-patch'
        policy_id = [string]$policy.policy_id
        policy_sha256 = 'sha256:' + $policyDigest
        suite = [string]$policy.suite
        suite_version = [string]$policy.suite_version
        original = [ordered]@{
            revision = $revision
            git_tree = $tree
            archive_sha256 = 'sha256:' + $originalArchiveDigest
            source_tree_sha256 = 'sha256:' + $originalSourceDigest
        }
        patch = [ordered]@{
            file = $publishedPatchName
            sha256 = 'sha256:' + (Get-Sha256 (Join-Path $staging $publishedPatchName))
            allowed_paths = $allowedPaths
        }
        patched_source_tree_sha256 = 'sha256:' + $patchedSourceDigest
        build = [ordered]@{
            invocation_count = 1
            maven_version = [string]$policy.maven_version
            java_major = $javaMajor
            offline = (-not $AllowDependencyDownload)
            tests = [ordered]@{
                total = $testTotal
                failures = 0
                errors = 0
                skipped = 0
                required_regressions = @($policy.required_tests)
            }
            artifact = $artifactFile.Name
            artifact_bytes = [long]$artifactFile.Length
            artifact_sha256 = 'sha256:' + $artifactDigest
        }
        validation = 'PASS'
        release_eligible = $false
        attempt_12_executed = $false
        attempt_16_executed = $false
        attempt_18_executed = $false
    }
    if ($isV3) {
        $manifest.patch['base_file'] = 'timeutils-rfc3339-z-dom-import.patch'
        $manifest.patch['base_sha256'] = 'sha256:' + (Get-Sha256 `
                (Join-Path $staging 'timeutils-rfc3339-z-dom-import.patch'))
    }
    $manifestPath = Join-Path $staging 'wfs20-1.43-rfc3339-patch-manifest.json'
    Write-JsonCreateNew $manifest $manifestPath
    $roundTrip = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($roundTrip.validation -cne 'PASS' -or $roundTrip.attempt_12_executed -ne $false -or
        $roundTrip.attempt_16_executed -ne $false -or
        $roundTrip.attempt_18_executed -ne $false -or
        $roundTrip.build.artifact_sha256 -cne ('sha256:' + (Get-Sha256 $artifactCopy))) {
        throw 'Published patch manifest failed post-write verification'
    }

    Move-Item -LiteralPath $staging -Destination $outputPath
    $published = $true
    [pscustomobject]@{
        schema_version = 1
        validation = 'PASS'
        original_revision_bound = $true
        patch_digest_bound = $true
        regression_tests = @($policy.required_tests).Count
        artifact_digest_recorded = $true
        build_invocations = 1
        attempt_12_executed = $false
        attempt_18_executed = $false
    } | ConvertTo-Json
}
catch {
    if (Test-Path -LiteralPath $staging -PathType Container) {
        $failedPath = $staging + '.failed'
        if (-not (Test-Path -LiteralPath $failedPath)) {
            Move-Item -LiteralPath $staging -Destination $failedPath
        }
    }
    throw
}
finally {
    if (-not $published -and (Test-Path -LiteralPath $staging -PathType Container)) {
        Write-Warning 'Patch build staging was preserved for diagnosis'
    }
}
