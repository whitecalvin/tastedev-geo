param(
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$rust = Split-Path -Parent $PSScriptRoot
$policyPath = Join-Path $rust 'docs\ogc-cite-suite-policy.json'
$maximumPolicyBytes = 1MB
$maximumRepositoryCount = 32
$maximumTrackedFileCount = 100000
$maximumPathBytes = 4096

function Get-RegularFileSnapshot {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [long]$MaximumBytes,
        [Parameter(Mandatory)] [string]$Kind
    )

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "$Kind is missing" }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or
        $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw "$Kind is invalid"
    }
    [pscustomobject]@{
        Path = $item.FullName
        Length = [long]$item.Length
        Digest = 'sha256:' + (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-UniqueJsonProperties {
    param(
        [Parameter(Mandatory)] [System.Text.Json.JsonElement]$Element,
        [int]$Depth = 0
    )

    if ($Depth -gt 32) { throw 'OGC CITE source policy nesting exceeds the limit' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) {
                throw 'OGC CITE source policy contains a duplicate object key'
            }
            Assert-UniqueJsonProperties -Element $property.Value -Depth ($Depth + 1)
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        foreach ($child in $Element.EnumerateArray()) {
            Assert-UniqueJsonProperties -Element $child -Depth ($Depth + 1)
        }
    }
}

function Get-SuitePolicy {
    $snapshot = Get-RegularFileSnapshot -Path $policyPath -MaximumBytes $maximumPolicyBytes `
        -Kind 'OGC CITE suite policy'
    $bytes = [IO.File]::ReadAllBytes($snapshot.Path)
    try {
        $options = [System.Text.Json.JsonDocumentOptions]::new()
        $options.AllowTrailingCommas = $false
        $options.CommentHandling = [System.Text.Json.JsonCommentHandling]::Disallow
        $stream = [IO.MemoryStream]::new($bytes, $false)
        try {
            $document = [System.Text.Json.JsonDocument]::Parse($stream, $options)
            try { Assert-UniqueJsonProperties -Element $document.RootElement } finally { $document.Dispose() }
        } finally {
            $stream.Dispose()
        }
        $policy = [Text.Encoding]::UTF8.GetString($bytes) | ConvertFrom-Json -Depth 16
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }

    $properties = @($policy.PSObject.Properties.Name | Sort-Object)
    if (@(Compare-Object $properties @('organization', 'reports', 'schema_version', 'teamengine') `
                -SyncWindow 0).Count -ne 0 -or
        [int]$policy.schema_version -ne 1 -or
        [string]$policy.organization -cne 'opengeospatial' -or
        @($policy.reports).Count -ne 7) {
        throw 'OGC CITE source policy root is invalid'
    }
    $teamProperties = @($policy.teamengine.PSObject.Properties.Name | Sort-Object)
    if (@(Compare-Object $teamProperties @('commit', 'suite_id', 'version') -SyncWindow 0).Count -ne 0 -or
        [string]$policy.teamengine.suite_id -cne 'teamengine' -or
        [string]$policy.teamengine.version -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$' -or
        [string]$policy.teamengine.commit -notmatch '^[0-9a-f]{40}$') {
        throw 'OGC CITE TEAM Engine source policy is invalid'
    }

    $seenRepositories = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    [void]$seenRepositories.Add('teamengine')
    foreach ($report in @($policy.reports)) {
        $reportProperties = @($report.PSObject.Properties.Name | Sort-Object)
        if (@(Compare-Object $reportProperties @(
                    'case_id', 'protocol_version', 'report_id', 'service', 'suite_commit',
                    'suite_id', 'suite_version') -SyncWindow 0).Count -ne 0 -or
            [string]$report.report_id -notmatch '^CITE-[0-9]{3}-[A-Z0-9]{3,8}$' -or
            [string]$report.case_id -notmatch '^CITE-[0-9]{3}$' -or
            [string]$report.service -notmatch '^(WMS|WFS|WMTS|WCS)$' -or
            [string]$report.protocol_version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+$' -or
            [string]$report.suite_id -notmatch '^ets-[a-z0-9]{3,16}$' -or
            [string]$report.suite_version -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$' -or
            [string]$report.suite_commit -notmatch '^[0-9a-f]{40}$' -or
            -not $seenRepositories.Add([string]$report.suite_id)) {
            throw 'OGC CITE ETS source policy is invalid or duplicated'
        }
    }
    if ($seenRepositories.Count -ne 8 -or $seenRepositories.Count -gt $maximumRepositoryCount) {
        throw 'OGC CITE source repository cardinality is invalid'
    }

    [pscustomobject]@{ Policy = $policy; Snapshot = $snapshot }
}

function Get-RepositoryContracts {
    param([Parameter(Mandatory)] $Policy)

    $contracts = [Collections.Generic.List[object]]::new()
    $contracts.Add([pscustomobject]@{
            RepositoryId = 'teamengine'
            Role = 'teamengine'
            Version = [string]$Policy.teamengine.version
            Commit = [string]$Policy.teamengine.commit
            ReportIds = @()
        })
    foreach ($report in @($Policy.reports)) {
        $contracts.Add([pscustomobject]@{
                RepositoryId = [string]$report.suite_id
                Role = 'ets'
                Version = [string]$report.suite_version
                Commit = [string]$report.suite_commit
                ReportIds = @([string]$report.report_id)
            })
    }
    @($contracts | Sort-Object RepositoryId)
}

function Invoke-BoundedGit {
    param(
        [Parameter(Mandatory)] [string]$RepositoryPath,
        [Parameter(Mandatory)] [string[]]$Arguments,
        [switch]$Capture
    )

    $output = @(& git -C $RepositoryPath @Arguments 2>$null)
    if ($LASTEXITCODE -ne 0) {
        $repositoryId = [IO.Path]::GetFileName([IO.Path]::GetFullPath($RepositoryPath))
        $operation = if ($Arguments.Count -gt 0) { $Arguments[0] } else { 'unknown' }
        throw "OGC CITE exact-source Git operation failed for $repositoryId during $operation (exit $LASTEXITCODE)"
    }
    if ($output.Count -gt $maximumTrackedFileCount) { throw 'OGC CITE Git output exceeds the limit' }
    if ($Capture) { return $output }
}

function Read-GitTreeInventory {
    param([Parameter(Mandatory)] [string]$RepositoryPath)

    # Keep this exact command visible to the static supply-chain policy.
    $lines = @(& git -C $RepositoryPath ls-tree -r --full-tree HEAD 2>$null)
    if ($LASTEXITCODE -ne 0 -or $lines.Count -eq 0 -or
        $lines.Count -gt $maximumTrackedFileCount) {
        throw 'OGC CITE tracked source inventory is invalid'
    }
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($line in $lines) {
        if ($line -notmatch '^([0-9]{6}) (blob|commit) ([0-9a-f]{40})\t(.+)$') {
            throw 'OGC CITE tracked source entry is malformed'
        }
        $mode = $Matches[1]
        $path = $Matches[4]
        if ($mode -eq '120000' -or $mode -eq '160000' -or
            $path.StartsWith('/') -or $path.Contains('\') -or
            $path -match '(^|/)\.\.(/|$)' -or $path -match '[\x00-\x1f\x7f]' -or
            [Text.Encoding]::UTF8.GetByteCount($path) -gt $maximumPathBytes -or
            -not $seen.Add($path)) {
            throw 'OGC CITE tracked source contains a linked, nested, unsafe, or duplicated entry'
        }
    }
    $lines.Count
}

function Write-CanonicalJsonCreateNew {
    param(
        [Parameter(Mandatory)] $Value,
        [Parameter(Mandatory)] [string]$Path
    )

    $json = (($Value | ConvertTo-Json -Depth 16) -replace "`r", '') + "`n"
    $bytes = [Text.Encoding]::UTF8.GetBytes($json)
    try {
        $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write,
            [IO.FileShare]::None)
        try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) } finally { $stream.Dispose() }
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function New-SourceManifest {
    param(
        [Parameter(Mandatory)] [string]$PolicyDigest,
        [Parameter(Mandatory)] [object[]]$Repositories
    )

    [ordered]@{
        schema_version = 1
        suite_policy_sha256 = $PolicyDigest
        organization = 'opengeospatial'
        fetch_mode = 'git-https-exact-commit'
        repository_count = $Repositories.Count
        repositories = @($Repositories)
    }
}

function Remove-OwnedSourceStaging {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [string]$RuntimeRoot
    )

    $fullPath = [IO.Path]::GetFullPath($Path)
    $fullRuntimeRoot = [IO.Path]::GetFullPath($RuntimeRoot)
    $pathComparison = if ([OperatingSystem]::IsWindows()) {
        [StringComparison]::OrdinalIgnoreCase
    } else { [StringComparison]::Ordinal }
    if (-not [IO.Path]::GetDirectoryName($fullPath).Equals($fullRuntimeRoot, $pathComparison) -or
        [IO.Path]::GetFileName($fullPath) -notmatch '^\.ogc-cite-source-staging-[0-9a-f]{32}$') {
        throw 'Refusing to remove an unowned OGC CITE source staging directory'
    }
    if (-not [IO.Directory]::Exists($fullPath)) { return }

    $rootItem = Get-Item -LiteralPath $fullPath -Force
    if ($rootItem.LinkType -or ($rootItem.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Refusing to remove a linked OGC CITE source staging directory'
    }
    $items = @(Get-ChildItem -LiteralPath $fullPath -Force -Recurse)
    if (@($items | Where-Object {
                $_.LinkType -or ($_.Attributes -band [IO.FileAttributes]::ReparsePoint)
            }).Count -ne 0) {
        throw 'Refusing to remove OGC CITE source staging containing a linked entry'
    }
    foreach ($item in @($items | Sort-Object { $_.FullName.Length } -Descending)) {
        if (-not $item.PSIsContainer) {
            [IO.File]::SetAttributes($item.FullName, [IO.FileAttributes]::Normal)
        }
    }
    [IO.Directory]::Delete($fullPath, $true)
}

function Invoke-SelfTest {
    $policyState = Get-SuitePolicy
    $contracts = @(Get-RepositoryContracts -Policy $policyState.Policy)
    if ($contracts.Count -ne 8 -or @($contracts | Where-Object Role -eq 'teamengine').Count -ne 1 -or
        @($contracts | Where-Object Role -eq 'ets').Count -ne 7) {
        throw 'OGC CITE source preparer self-test contract cardinality failed'
    }
    $records = @($contracts | ForEach-Object {
            [ordered]@{
                repository_id = $_.RepositoryId
                role = $_.Role
                version = $_.Version
                commit = $_.Commit
                tree_sha1 = 'a' * 40
                tracked_file_count = 1
                report_ids = @($_.ReportIds)
            }
        })
    $manifest = New-SourceManifest -PolicyDigest $policyState.Snapshot.Digest -Repositories $records
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) `
        ("tastegeo-ogc-source-preparer-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporaryRoot) | Out-Null
    try {
        $path = Join-Path $temporaryRoot 'ogc-cite-runner-source-manifest.json'
        Write-CanonicalJsonCreateNew -Value $manifest -Path $path
        $roundTrip = Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
        if ([int]$roundTrip.schema_version -ne 1 -or
            [string]$roundTrip.suite_policy_sha256 -cne $policyState.Snapshot.Digest -or
            [int]$roundTrip.repository_count -ne 8 -or @($roundTrip.repositories).Count -ne 8) {
            throw 'OGC CITE source preparer self-test manifest is invalid'
        }
        $overwriteRejected = $false
        try { Write-CanonicalJsonCreateNew -Value $manifest -Path $path } catch { $overwriteRejected = $true }
        if (-not $overwriteRejected) { throw 'OGC CITE source preparer accepted manifest overwrite' }

        $cleanupTarget = Join-Path $temporaryRoot `
            ('.ogc-cite-source-staging-' + [Guid]::NewGuid().ToString('N'))
        [IO.Directory]::CreateDirectory($cleanupTarget) | Out-Null
        $readOnlyFile = Join-Path $cleanupTarget 'read-only-object'
        [IO.File]::WriteAllText($readOnlyFile, 'object')
        [IO.File]::SetAttributes($readOnlyFile, [IO.FileAttributes]::ReadOnly)
        Remove-OwnedSourceStaging -Path $cleanupTarget -RuntimeRoot $temporaryRoot
        if ([IO.Directory]::Exists($cleanupTarget)) {
            throw 'OGC CITE source preparer self-test cleanup failed'
        }
    } finally {
        if ([IO.Directory]::Exists($temporaryRoot)) { [IO.Directory]::Delete($temporaryRoot, $true) }
    }
    Write-Output 'OGC_CITE_RUNNER_SOURCE_PREPARER_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }
if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    throw 'OutputDirectory is required'
}
if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
    throw 'Git is required for OGC CITE exact-source preparation'
}

$runtimeRoot = [IO.Path]::GetFullPath((Join-Path $rust '.runtime'))
if (-not [IO.Directory]::Exists($runtimeRoot)) { [IO.Directory]::CreateDirectory($runtimeRoot) | Out-Null }
$output = [IO.Path]::GetFullPath($OutputDirectory)
$name = [IO.Path]::GetFileName($output)
$comparison = if ([OperatingSystem]::IsWindows()) {
    [StringComparison]::OrdinalIgnoreCase
} else { [StringComparison]::Ordinal }
if (-not [IO.Path]::GetDirectoryName($output).Equals($runtimeRoot, $comparison) -or
    $name -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,95}$' -or
    $name -match '^(?i:con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)' -or
    [IO.File]::Exists($output) -or [IO.Directory]::Exists($output)) {
    throw 'OGC CITE source output must be a new safe child of the Rust .runtime directory'
}

$policyState = Get-SuitePolicy
$contracts = @(Get-RepositoryContracts -Policy $policyState.Policy)
$staging = Join-Path $runtimeRoot ('.ogc-cite-source-staging-' + [Guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($staging) | Out-Null
try {
    $sources = Join-Path $staging 'sources'
    [IO.Directory]::CreateDirectory($sources) | Out-Null
    $records = [Collections.Generic.List[object]]::new()
    foreach ($contract in $contracts) {
        $repositoryPath = Join-Path $sources $contract.RepositoryId
        [IO.Directory]::CreateDirectory($repositoryPath) | Out-Null
        & git -C $repositoryPath init --quiet 2>$null
        if ($LASTEXITCODE -ne 0) { throw 'OGC CITE source repository initialization failed' }
        if ([OperatingSystem]::IsWindows()) {
            Invoke-BoundedGit -RepositoryPath $repositoryPath `
                -Arguments @('config', '--local', 'core.longpaths', 'true')
        }
        $remote = "https://github.com/opengeospatial/$($contract.RepositoryId).git"
        Invoke-BoundedGit -RepositoryPath $repositoryPath -Arguments @('remote', 'add', 'origin', $remote)
        Invoke-BoundedGit -RepositoryPath $repositoryPath `
            -Arguments @('fetch', '--quiet', '--depth', '1', 'origin', $contract.Commit)
        Invoke-BoundedGit -RepositoryPath $repositoryPath `
            -Arguments @('checkout', '--quiet', '--detach', $contract.Commit)
        $head = (@(Invoke-BoundedGit -RepositoryPath $repositoryPath `
                    -Arguments @('rev-parse', 'HEAD') -Capture) -join '').Trim()
        # Keep git rev-parse and the exact detached identity in the executable contract.
        if ($head -cne $contract.Commit) { throw 'OGC CITE source commit identity mismatch' }
        $tree = (@(Invoke-BoundedGit -RepositoryPath $repositoryPath `
                    -Arguments @('rev-parse', 'HEAD^{tree}') -Capture) -join '').Trim()
        if ($tree -notmatch '^[0-9a-f]{40}$') { throw 'OGC CITE source tree identity is invalid' }
        $status = @(Invoke-BoundedGit -RepositoryPath $repositoryPath `
                -Arguments @('status', '--porcelain=v1', '--untracked-files=no') -Capture)
        if ($status.Count -ne 0) { throw 'OGC CITE source checkout is not clean' }
        $trackedFileCount = Read-GitTreeInventory -RepositoryPath $repositoryPath
        $records.Add([ordered]@{
                repository_id = $contract.RepositoryId
                role = $contract.Role
                version = $contract.Version
                commit = $contract.Commit
                tree_sha1 = $tree
                tracked_file_count = $trackedFileCount
                report_ids = @($contract.ReportIds)
            })
    }
    $manifest = New-SourceManifest -PolicyDigest $policyState.Snapshot.Digest `
        -Repositories @($records)
    $manifestPath = Join-Path $staging 'ogc-cite-runner-source-manifest.json'
    Write-CanonicalJsonCreateNew -Value $manifest -Path $manifestPath
    [IO.Directory]::Move($staging, $output)
    $staging = $null
    $roundTrip = Get-Content -LiteralPath `
        (Join-Path $output 'ogc-cite-runner-source-manifest.json') -Raw -Encoding UTF8 |
        ConvertFrom-Json -Depth 16
    if ([int]$roundTrip.repository_count -ne 8 -or @($roundTrip.repositories).Count -ne 8 -or
        [string]$roundTrip.suite_policy_sha256 -cne $policyState.Snapshot.Digest) {
        throw 'OGC CITE source manifest post-publication verification failed'
    }
    Write-Output 'OGC_CITE_RUNNER_SOURCE_REPOSITORY_COUNT=8'
    Write-Output 'OGC_CITE_RUNNER_SOURCE_PREPARER_GATE=PASS'
} catch {
    $operationError = $_
    if ($null -ne $staging -and [IO.Directory]::Exists($staging)) {
        try {
            Remove-OwnedSourceStaging -Path $staging -RuntimeRoot $runtimeRoot
        } catch {
            Write-Warning 'OGC CITE owned source staging cleanup failed; the original operation error is preserved'
        }
    }
    throw $operationError
}
