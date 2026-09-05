. (Join-Path $PSScriptRoot 'endurance-qualification-binding.ps1')

function Get-Revision4BundleDigest {
    param([Parameter(Mandatory)][string]$Path)

    return 'sha256:' + (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Assert-Revision4BundleRegularFile {
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][uint64]$MaximumBytes
    )

    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if (-not $item.PSIsContainer -and
        -not ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -and
        [uint64]$item.Length -le $MaximumBytes) {
        return $item
    }
    throw 'revision 4 bundle contains an invalid file'
}

function Get-Revision4BundleExpectedFiles {
    return @(
        'candidate/server.exe'
        'qualification/manifest.json'
        'qualification/wms-only.json'
        'qualification/wcs-only.json'
        'qualification/mixed.json'
        'qualification/paired-summary.json'
        'qualification/paired-checkpoint.json'
    )
}

function Test-Revision4RemoteHostBundle {
    param(
        [Parameter(Mandatory)][string]$BundleDirectory,
        [Parameter(Mandatory)][string]$CurrentSourceCommit
    )

    if ($CurrentSourceCommit -notmatch '^[0-9a-f]{40}$') {
        throw 'revision 4 bundle source identity is invalid'
    }
    $root = (Resolve-Path -LiteralPath $BundleDirectory -ErrorAction Stop).Path
    $rootItem = Get-Item -LiteralPath $root -Force
    if (-not $rootItem.PSIsContainer -or
        ($rootItem.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'revision 4 bundle root is invalid'
    }

    $allItems = @(Get-ChildItem -LiteralPath $root -Recurse -Force)
    if (@($allItems | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint }).Count -ne 0) {
        throw 'revision 4 bundle must not contain filesystem links'
    }
    $directories = @($allItems | Where-Object { $_.PSIsContainer } | ForEach-Object {
        $_.FullName.Substring($root.Length).TrimStart([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar).Replace('\', '/')
    } | Sort-Object)
    $expectedDirectories = @('candidate', 'qualification')
    if ($directories.Count -ne $expectedDirectories.Count -or
        (Compare-Object -ReferenceObject $expectedDirectories -DifferenceObject $directories)) {
        throw 'revision 4 bundle directory set is invalid'
    }

    $expected = @(Get-Revision4BundleExpectedFiles)
    $allowed = @($expected + @('transfer-manifest.json') | Sort-Object)
    $actual = @($allItems | Where-Object { -not $_.PSIsContainer } | ForEach-Object {
        $_.FullName.Substring($root.Length).TrimStart([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar).Replace('\', '/')
    } | Sort-Object)
    if ($actual.Count -ne $allowed.Count -or
        (Compare-Object -ReferenceObject $allowed -DifferenceObject $actual)) {
        throw 'revision 4 bundle file set is invalid'
    }

    $transferPath = Join-Path $root 'transfer-manifest.json'
    Assert-Revision4BundleRegularFile -Path $transferPath -MaximumBytes 1MB | Out-Null
    $transfer = Get-Content -LiteralPath $transferPath -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($transfer.schema_version -ne 1 -or
        $transfer.workload_revision -ne 4 -or
        [string]$transfer.source_commit -ne $CurrentSourceCommit -or
        @($transfer.files).Count -ne $expected.Count) {
        throw 'revision 4 transfer manifest identity is invalid'
    }

    $rowsByPath = @{}
    foreach ($row in @($transfer.files)) {
        $relativePath = [string]$row.relative_path
        if ($relativePath -notin $expected -or $rowsByPath.ContainsKey($relativePath) -or
            [string]$row.sha256 -notmatch '^sha256:[0-9a-f]{64}$' -or
            [uint64]$row.size_bytes -eq 0) {
            throw 'revision 4 transfer manifest file row is invalid'
        }
        $rowsByPath[$relativePath] = $row
    }
    foreach ($relativePath in $expected) {
        if (-not $rowsByPath.ContainsKey($relativePath)) {
            throw 'revision 4 transfer manifest is incomplete'
        }
        $path = Join-Path $root ($relativePath.Replace('/', [IO.Path]::DirectorySeparatorChar))
        $limit = if ($relativePath -eq 'candidate/server.exe') { 256MB } else { 128MB }
        $item = Assert-Revision4BundleRegularFile -Path $path -MaximumBytes $limit
        $row = $rowsByPath[$relativePath]
        if ([uint64]$item.Length -ne [uint64]$row.size_bytes -or
            (Get-Revision4BundleDigest $path) -ne [string]$row.sha256) {
            throw 'revision 4 bundle digest verification failed'
        }
    }

    $binding = Get-EnduranceQualificationBinding `
        -ManifestPath (Join-Path $root 'qualification/manifest.json') `
        -CandidateBinary (Join-Path $root 'candidate/server.exe') `
        -CurrentSourceCommit $CurrentSourceCommit
    Assert-EnduranceQualificationBindingPreserved $binding

    return [pscustomobject]@{
        SchemaVersion = 1
        WorkloadRevision = 4
        SourceCommit = $CurrentSourceCommit
        FileCount = [uint64]$expected.Count
        QualificationArtifactCount = [uint64]$binding.Evidence.qualification_artifact_count
    }
}

function New-Revision4RemoteHostBundle {
    param(
        [Parameter(Mandatory)][string]$OutputDirectory,
        [Parameter(Mandatory)][string]$QualificationManifest,
        [Parameter(Mandatory)][string]$CandidateBinary,
        [Parameter(Mandatory)][string]$CurrentSourceCommit
    )

    if ($CurrentSourceCommit -notmatch '^[0-9a-f]{40}$') {
        throw 'revision 4 bundle source identity is invalid'
    }
    $outputFull = [IO.Path]::GetFullPath($OutputDirectory).TrimEnd([IO.Path]::DirectorySeparatorChar)
    $parentFull = [IO.Path]::GetFullPath((Split-Path -Parent $outputFull)).TrimEnd([IO.Path]::DirectorySeparatorChar)
    if ([string]::IsNullOrWhiteSpace($parentFull) -or
        -not $outputFull.StartsWith($parentFull + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase) -or
        (Test-Path -LiteralPath $outputFull)) {
        throw 'revision 4 bundle output must be a new child directory'
    }

    $binding = Get-EnduranceQualificationBinding -ManifestPath $QualificationManifest `
        -CandidateBinary $CandidateBinary -CurrentSourceCommit $CurrentSourceCommit
    $created = $false
    try {
        [IO.Directory]::CreateDirectory((Join-Path $outputFull 'candidate')) | Out-Null
        [IO.Directory]::CreateDirectory((Join-Path $outputFull 'qualification')) | Out-Null
        $created = $true

        Copy-Item -LiteralPath $binding.CandidateBinary -Destination (Join-Path $outputFull 'candidate/server.exe')
        Copy-Item -LiteralPath $binding.ManifestPath -Destination (Join-Path $outputFull 'qualification/manifest.json')
        foreach ($artifactPath in $binding.ArtifactPaths) {
            Copy-Item -LiteralPath $artifactPath -Destination (Join-Path $outputFull ('qualification/' + (Split-Path -Leaf $artifactPath)))
        }

        $rows = foreach ($relativePath in Get-Revision4BundleExpectedFiles) {
            $path = Join-Path $outputFull ($relativePath.Replace('/', [IO.Path]::DirectorySeparatorChar))
            $item = Get-Item -LiteralPath $path
            [ordered]@{
                relative_path = $relativePath
                size_bytes = [uint64]$item.Length
                sha256 = Get-Revision4BundleDigest $path
            }
        }
        [ordered]@{
            schema_version = 1
            workload_revision = 4
            source_commit = $CurrentSourceCommit
            files = @($rows)
        } | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $outputFull 'transfer-manifest.json') -Encoding UTF8

        $result = Test-Revision4RemoteHostBundle -BundleDirectory $outputFull -CurrentSourceCommit $CurrentSourceCommit
        Assert-EnduranceQualificationBindingPreserved $binding
        return $result
    } catch {
        if ($created -and (Test-Path -LiteralPath $outputFull) -and
            $outputFull.StartsWith($parentFull + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
            Remove-Item -LiteralPath $outputFull -Recurse -Force
        }
        throw
    }
}
