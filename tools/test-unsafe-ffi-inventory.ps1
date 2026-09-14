param(
    [switch]$VerifyReleaseBinary,
    [switch]$SelfTest,
    [string]$BuildSourceInventoryPath,
    [string]$NativeSourceInventoryPath,
    [string]$BuildHelperSourceInventoryPath
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$inventoryPath = Join-Path $rust 'docs\unsafe-ffi-inventory.json'
$defaultBuildSourceInventoryPath = Join-Path $rust 'docs\custom-build-source-inventory.json'
$defaultNativeSourceInventoryPath = Join-Path $rust 'docs\native-source-inventory.json'
$defaultBuildHelperSourceInventoryPath = Join-Path $rust 'docs\build-helper-source-inventory.json'
$moduleDeclarationPattern =
    '(?ms)(?<attrs>(?:^[ \t]*#\[[^\r\n]*\][ \t]*\r?\n)*)' +
    '^[ \t]*(?:pub(?:\([^\r\n)]*\))?[ \t]+)?' +
    'mod[ \t]+(?<name>[a-zA-Z_][a-zA-Z0-9_]*)[ \t]*;'
$processSurfacePattern = '(?i)std::process|Command::new|\.command\s*\('
$networkSurfacePattern =
    '(?i)TcpStream|UdpSocket|reqwest|ureq|hyper::|curl\b|wget\b|Invoke-WebRequest|git\s+clone'
$buildSourceInventoryPath = if ([string]::IsNullOrWhiteSpace($BuildSourceInventoryPath)) {
    $defaultBuildSourceInventoryPath
} else {
    $BuildSourceInventoryPath
}
$nativeSourceInventoryPath = if ([string]::IsNullOrWhiteSpace($NativeSourceInventoryPath)) {
    $defaultNativeSourceInventoryPath
} else {
    $NativeSourceInventoryPath
}
$buildHelperSourceInventoryPath = if ([string]::IsNullOrWhiteSpace($BuildHelperSourceInventoryPath)) {
    $defaultBuildHelperSourceInventoryPath
} else {
    $BuildHelperSourceInventoryPath
}

function Get-SourceTreeSummary {
    param(
        [Parameter(Mandatory)] [string]$Root,
        [Parameter(Mandatory)] [string[]]$Extensions,
        [Parameter(Mandatory)] [AllowEmptyCollection()] [string[]]$ExactNames,
        [Parameter(Mandatory)] [long]$MaximumFileCount,
        [Parameter(Mandatory)] [long]$MaximumFileBytes,
        [Parameter(Mandatory)] [long]$MaximumTotalBytes,
        [switch]$ClassifyRust
    )

    $items = @(Get-ChildItem -LiteralPath $Root -Recurse -Force)
    if (@($items | Where-Object {
                ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0
            }).Count -ne 0) {
        throw 'linked package source tree contains a reparse point'
    }
    $filesByName = [Collections.Generic.Dictionary[string,IO.FileInfo]]::new(
        [StringComparer]::Ordinal)
    $relativeNames = [Collections.Generic.List[string]]::new()
    $totalBytes = 0L
    $processSurfaceFileCount = 0L
    $networkSurfaceFileCount = 0L
    foreach ($file in @($items | Where-Object { -not $_.PSIsContainer })) {
        $extension = $file.Extension.ToLowerInvariant()
        if ($extension -notin $Extensions -and $file.Name -cnotin $ExactNames) {
            continue
        }
        if ($file.Length -lt 0 -or $file.Length -gt $MaximumFileBytes) {
            throw 'linked package source file exceeds its bounded size'
        }
        $relativeName = [IO.Path]::GetRelativePath($Root, $file.FullName).Replace('\', '/')
        if ([string]::IsNullOrWhiteSpace($relativeName) -or
            $relativeName -match '[\x00-\x1f\x7f]' -or
            @($relativeName.Split('/') | Where-Object { $_ -in @('', '.', '..') }).Count -ne 0 -or
            $filesByName.ContainsKey($relativeName)) {
            throw 'linked package source tree contains an unsafe or duplicate path'
        }
        $totalBytes += [long]$file.Length
        if ($relativeNames.Count -ge $MaximumFileCount -or $totalBytes -gt $MaximumTotalBytes) {
            throw 'linked package source tree exceeds its bounded inventory'
        }
        $filesByName.Add($relativeName, $file)
        $relativeNames.Add($relativeName)
        if ($ClassifyRust) {
            $sourceText = Get-Content -LiteralPath $file.FullName -Raw
            if ($sourceText -match $processSurfacePattern) { $processSurfaceFileCount++ }
            if ($sourceText -match $networkSurfacePattern) { $networkSurfaceFileCount++ }
        }
    }
    $relativeNames.Sort([StringComparer]::Ordinal)
    $treeHasher = [Security.Cryptography.IncrementalHash]::CreateHash(
        [Security.Cryptography.HashAlgorithmName]::SHA256)
    try {
        foreach ($relativeName in $relativeNames) {
            $file = $filesByName[$relativeName]
            $fileHash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.
                ToLowerInvariant()
            $lengthText = $file.Length.ToString([Globalization.CultureInfo]::InvariantCulture)
            $record = [Text.Encoding]::UTF8.GetBytes(
                "$relativeName`0$lengthText`0$fileHash`n")
            $treeHasher.AppendData($record)
        }
        $treeHash = [Convert]::ToHexString($treeHasher.GetHashAndReset()).ToLowerInvariant()
    } finally {
        $treeHasher.Dispose()
    }
    [pscustomobject]@{
        FileCount = [long]$relativeNames.Count
        TotalBytes = $totalBytes
        TreeSha256 = $treeHash
        ProcessSurfaceFileCount = $processSurfaceFileCount
        NetworkSurfaceFileCount = $networkSurfaceFileCount
    }
}

if ($SelfTest) {
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) (
        "geoserver-rs-custom-build-source-$PID-$([guid]::NewGuid().ToString('N'))")
    try {
        New-Item -ItemType Directory -Path $temporaryRoot | Out-Null
        $mutatedInventoryPath = Join-Path $temporaryRoot 'custom-build-source-inventory.json'
        $mutatedInventory = Get-Content -LiteralPath $defaultBuildSourceInventoryPath -Raw |
            ConvertFrom-Json
        $moduleEntry = @($mutatedInventory.entries | Where-Object {
                @($_.module_sources | Where-Object { $null -ne $_ }).Count -gt 0
            } | Select-Object -First 1)
        if ($moduleEntry.Count -ne 1) {
            throw 'custom build module source self-test fixture is missing'
        }
        $moduleEntry[0].module_sources[0].sha256 = '0' * 64
        $mutatedInventory | ConvertTo-Json -Depth 16 | Set-Content `
            -LiteralPath $mutatedInventoryPath `
            -Encoding utf8NoBOM
        $rejected = $false
        try {
            & $PSCommandPath -BuildSourceInventoryPath $mutatedInventoryPath *> $null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'custom build source self-test accepted module hash drift'
        }

        $mutatedNativeInventoryPath = Join-Path $temporaryRoot 'native-source-inventory.json'
        $mutatedNativeInventory = Get-Content -LiteralPath $defaultNativeSourceInventoryPath -Raw |
            ConvertFrom-Json
        if (@($mutatedNativeInventory.entries).Count -eq 0) {
            throw 'native source self-test fixture is missing'
        }
        $mutatedNativeInventory.entries[0].native_tree_sha256 = '0' * 64
        $mutatedNativeInventory | ConvertTo-Json -Depth 16 | Set-Content `
            -LiteralPath $mutatedNativeInventoryPath `
            -Encoding utf8NoBOM
        $rejected = $false
        try {
            & $PSCommandPath -NativeSourceInventoryPath $mutatedNativeInventoryPath *> $null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'native source self-test accepted tree hash drift'
        }

        $mutatedBuildHelperInventoryPath = Join-Path `
            $temporaryRoot `
            'build-helper-source-inventory.json'
        $mutatedBuildHelperInventory = Get-Content `
            -LiteralPath $defaultBuildHelperSourceInventoryPath `
            -Raw | ConvertFrom-Json
        if (@($mutatedBuildHelperInventory.entries).Count -eq 0) {
            throw 'build helper source self-test fixture is missing'
        }
        $mutatedBuildHelperInventory.entries[0].tree_sha256 = '0' * 64
        $mutatedBuildHelperInventory | ConvertTo-Json -Depth 16 | Set-Content `
            -LiteralPath $mutatedBuildHelperInventoryPath `
            -Encoding utf8NoBOM
        $rejected = $false
        try {
            & $PSCommandPath `
                -BuildHelperSourceInventoryPath $mutatedBuildHelperInventoryPath *> $null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'build helper source self-test accepted tree hash drift'
        }
        Write-Output 'UNSAFE_FFI_CUSTOM_BUILD_SOURCE_SELF_TEST=PASS'
        Write-Output 'UNSAFE_FFI_NATIVE_SOURCE_SELF_TEST=PASS'
        Write-Output 'UNSAFE_FFI_BUILD_HELPER_SOURCE_SELF_TEST=PASS'
    } finally {
        if (Test-Path -LiteralPath $temporaryRoot -PathType Container) {
            Remove-Item -LiteralPath $temporaryRoot -Recurse -Force
        }
    }
    exit 0
}

if (-not (Test-Path -LiteralPath $inventoryPath -PathType Leaf)) {
    throw 'unsafe/FFI inventory is missing'
}
if (-not (Test-Path -LiteralPath $buildSourceInventoryPath -PathType Leaf)) {
    throw 'custom build source inventory is missing'
}
if (-not (Test-Path -LiteralPath $nativeSourceInventoryPath -PathType Leaf)) {
    throw 'native source inventory is missing'
}
if (-not (Test-Path -LiteralPath $buildHelperSourceInventoryPath -PathType Leaf)) {
    throw 'build helper source inventory is missing'
}
$inventory = Get-Content -LiteralPath $inventoryPath -Raw | ConvertFrom-Json
$buildSourceInventory = Get-Content -LiteralPath $buildSourceInventoryPath -Raw | ConvertFrom-Json
$nativeSourceInventory = Get-Content -LiteralPath $nativeSourceInventoryPath -Raw | ConvertFrom-Json
$buildHelperSourceInventory = Get-Content -LiteralPath $buildHelperSourceInventoryPath -Raw |
    ConvertFrom-Json
if ($inventory.schema_version -ne 1 -or $inventory.release_evidence -ne $false -or
    $inventory.workspace_unsafe_policy -ne 'deny') {
    throw 'unsafe/FFI inventory metadata is invalid'
}
if ($buildSourceInventory.schema_version -ne 3 -or
    $buildSourceInventory.scope -ne 'custom-build-entry-and-static-module-closure' -or
    $buildSourceInventory.network_surface_policy -ne 'deny') {
    throw 'custom build source inventory metadata is invalid'
}
$expectedNativeExtensions = @(
    '.c', '.cc', '.cpp', '.cxx', '.h', '.hh', '.hpp', '.hxx', '.s', '.asm', '.inc', '.inl')
$expectedBuildSupportExtensions = @('.cmake', '.mk', '.pl', '.py', '.gn', '.gni', '.bzl', '.def')
$expectedBuildSupportNames = @('CMakeLists.txt', 'Makefile', 'BUILD', 'BUILD.bazel')
if ($nativeSourceInventory.schema_version -ne 1 -or
    $nativeSourceInventory.scope -ne 'linked-package-vendored-native-source' -or
    $nativeSourceInventory.maximum_file_count_per_tree -ne 10000 -or
    $nativeSourceInventory.maximum_file_bytes -ne 67108864 -or
    $nativeSourceInventory.maximum_total_bytes_per_tree -ne 536870912 -or
    [string]::Join("`n", @($nativeSourceInventory.native_extensions)) -cne
        [string]::Join("`n", $expectedNativeExtensions) -or
    [string]::Join("`n", @($nativeSourceInventory.build_support_extensions)) -cne
        [string]::Join("`n", $expectedBuildSupportExtensions) -or
    [string]::Join("`n", @($nativeSourceInventory.build_support_names)) -cne
        [string]::Join("`n", $expectedBuildSupportNames)) {
    throw 'native source inventory metadata is invalid'
}
if ($buildHelperSourceInventory.schema_version -ne 1 -or
    $buildHelperSourceInventory.scope -ne 'locked-build-dependency-rust-source' -or
    $buildHelperSourceInventory.network_surface_policy -ne 'inventory-and-host-network-none' -or
    $buildHelperSourceInventory.maximum_file_count_per_tree -ne 1000 -or
    $buildHelperSourceInventory.maximum_file_bytes -ne 16777216 -or
    $buildHelperSourceInventory.maximum_total_bytes_per_tree -ne 67108864 -or
    [string]::Join("`n", @($buildHelperSourceInventory.extensions)) -cne '.rs') {
    throw 'build helper source inventory metadata is invalid'
}

$declared = @($inventory.linked_packages)
if ($declared.Count -eq 0) { throw 'linked package inventory is empty' }
$declaredKeys = @{}
foreach ($package in $declared) {
    if ($package.name -notmatch '^[a-zA-Z0-9_-]+$' -or
        [string]::IsNullOrWhiteSpace($package.version) -or
        $package.links -notmatch '^[a-zA-Z0-9_.-]+$' -or
        $package.boundary -notmatch '^[a-z0-9-]+$') {
        throw 'linked package inventory entry is invalid'
    }
    $key = "$($package.name)|$($package.version)|$($package.links)"
    if ($declaredKeys.ContainsKey($key)) { throw 'linked package inventory contains a duplicate' }
    $declaredKeys[$key] = $true
}
$declaredNativeSources = @($nativeSourceInventory.entries)
if ($declaredNativeSources.Count -ne $declared.Count) {
    throw 'native source inventory count changed'
}
$declaredNativeSourceByKey = @{}
foreach ($entry in $declaredNativeSources) {
    if ($entry.name -notmatch '^[a-zA-Z0-9_-]+$' -or
        [string]::IsNullOrWhiteSpace($entry.version) -or
        $entry.native_file_count -isnot [long] -or $entry.native_file_count -lt 0 -or
        $entry.native_total_bytes -isnot [long] -or $entry.native_total_bytes -lt 0 -or
        $entry.native_tree_sha256 -notmatch '^[a-f0-9]{64}$' -or
        $entry.build_support_file_count -isnot [long] -or
        $entry.build_support_file_count -lt 0 -or
        $entry.build_support_total_bytes -isnot [long] -or
        $entry.build_support_total_bytes -lt 0 -or
        $entry.build_support_tree_sha256 -notmatch '^[a-f0-9]{64}$') {
        throw 'native source inventory entry is invalid'
    }
    $key = "$($entry.name)|$($entry.version)"
    if ($declaredNativeSourceByKey.ContainsKey($key)) {
        throw 'native source inventory contains a duplicate'
    }
    if (@($declared | Where-Object {
                $_.name -eq $entry.name -and $_.version -eq $entry.version
            }).Count -ne 1) {
        throw 'native source inventory contains an unknown linked package'
    }
    $declaredNativeSourceByKey[$key] = $entry
}

Push-Location $rust
try {
    $metadataText = (& cargo metadata --format-version 1 --locked 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0) { throw 'locked Cargo metadata failed' }
$metadata = $metadataText | ConvertFrom-Json
} finally {
    Pop-Location
}
$packageById = @{}
foreach ($package in $metadata.packages) { $packageById[$package.id] = $package }
$declaredBuildDependencies = @($inventory.build_dependencies)
if ($declaredBuildDependencies.Count -eq 0) { throw 'build dependency inventory is empty' }
$declaredBuildDependencyKeys = @{}
foreach ($package in $declaredBuildDependencies) {
    if ($package.name -notmatch '^[a-zA-Z0-9_-]+$' -or
        [string]::IsNullOrWhiteSpace($package.version)) {
        throw 'build dependency inventory entry is invalid'
    }
    $key = "$($package.name)|$($package.version)"
    if ($declaredBuildDependencyKeys.ContainsKey($key)) {
        throw 'build dependency inventory contains a duplicate'
    }
    $declaredBuildDependencyKeys[$key] = $true
}
$declaredBuildHelperSources = @($buildHelperSourceInventory.entries)
if ($declaredBuildHelperSources.Count -ne $declaredBuildDependencies.Count) {
    throw 'build helper source inventory count changed'
}
$declaredBuildHelperSourceByKey = @{}
foreach ($entry in $declaredBuildHelperSources) {
    if ($entry.name -notmatch '^[a-zA-Z0-9_-]+$' -or
        [string]::IsNullOrWhiteSpace($entry.version) -or
        $entry.file_count -isnot [long] -or $entry.file_count -le 0 -or
        $entry.total_bytes -isnot [long] -or $entry.total_bytes -le 0 -or
        $entry.tree_sha256 -notmatch '^[a-f0-9]{64}$' -or
        $entry.process_surface_file_count -isnot [long] -or
        $entry.process_surface_file_count -lt 0 -or
        $entry.process_surface_file_count -gt $entry.file_count -or
        $entry.network_surface_file_count -isnot [long] -or
        $entry.network_surface_file_count -lt 0 -or
        $entry.network_surface_file_count -gt $entry.file_count) {
        throw 'build helper source inventory entry is invalid'
    }
    $key = "$($entry.name)|$($entry.version)"
    if ($declaredBuildHelperSourceByKey.ContainsKey($key) -or
        -not $declaredBuildDependencyKeys.ContainsKey($key)) {
        throw 'build helper source inventory contains a duplicate or unknown package'
    }
    $declaredBuildHelperSourceByKey[$key] = $entry
}
$observedBuildDependencyKeys = @{}
foreach ($node in $metadata.resolve.nodes) {
    foreach ($dependency in $node.deps) {
        $isBuildDependency = @($dependency.dep_kinds | Where-Object { $_.kind -eq 'build' }).Count -gt 0
        if (-not $isBuildDependency) { continue }
        $package = $packageById[$dependency.pkg]
        if ($null -eq $package) { throw 'build dependency package is missing from Cargo metadata' }
        $observedBuildDependencyKeys["$($package.name)|$($package.version)"] = $true
    }
}
if ($observedBuildDependencyKeys.Count -ne $declaredBuildDependencyKeys.Count) {
    throw 'build dependency inventory count changed'
}
foreach ($key in $observedBuildDependencyKeys.Keys) {
    if (-not $declaredBuildDependencyKeys.ContainsKey($key)) {
        throw 'build dependency inventory drift detected'
    }
}
$buildHelperFileCount = 0L
$buildHelperTotalBytes = 0L
$buildHelperProcessSurfaceFileCount = 0L
$buildHelperNetworkSurfaceFileCount = 0L
foreach ($declaredBuildHelperSource in $declaredBuildHelperSources) {
    $matchingPackages = @($metadata.packages | Where-Object {
            $_.name -eq $declaredBuildHelperSource.name -and
            $_.version -eq $declaredBuildHelperSource.version
        })
    if ($matchingPackages.Count -ne 1) {
        throw 'build helper source package resolution is missing or ambiguous'
    }
    $packageRoot = [IO.Path]::GetFullPath(
        (Split-Path -Parent $matchingPackages[0].manifest_path))
    $summary = Get-SourceTreeSummary `
        -Root $packageRoot `
        -Extensions @('.rs') `
        -ExactNames @() `
        -MaximumFileCount $buildHelperSourceInventory.maximum_file_count_per_tree `
        -MaximumFileBytes $buildHelperSourceInventory.maximum_file_bytes `
        -MaximumTotalBytes $buildHelperSourceInventory.maximum_total_bytes_per_tree `
        -ClassifyRust
    if ($summary.FileCount -ne $declaredBuildHelperSource.file_count -or
        $summary.TotalBytes -ne $declaredBuildHelperSource.total_bytes -or
        $summary.TreeSha256 -ne $declaredBuildHelperSource.tree_sha256 -or
        $summary.ProcessSurfaceFileCount -ne
            $declaredBuildHelperSource.process_surface_file_count -or
        $summary.NetworkSurfaceFileCount -ne
            $declaredBuildHelperSource.network_surface_file_count) {
        throw 'build helper source inventory drift detected'
    }
    $buildHelperFileCount += $summary.FileCount
    $buildHelperTotalBytes += $summary.TotalBytes
    $buildHelperProcessSurfaceFileCount += $summary.ProcessSurfaceFileCount
    $buildHelperNetworkSurfaceFileCount += $summary.NetworkSurfaceFileCount
}

$declaredBuilds = @($inventory.custom_build_packages)
if ($declaredBuilds.Count -eq 0) { throw 'custom build package inventory is empty' }
$declaredBuildKeys = @{}
foreach ($package in $declaredBuilds) {
    if ($package.name -notmatch '^[a-zA-Z0-9_-]+$' -or
        [string]::IsNullOrWhiteSpace($package.version)) {
        throw 'custom build package inventory entry is invalid'
    }
    $key = "$($package.name)|$($package.version)"
    if ($declaredBuildKeys.ContainsKey($key)) {
        throw 'custom build package inventory contains a duplicate'
    }
    $declaredBuildKeys[$key] = $true
}
$observedBuildKeys = @{}
foreach ($package in $metadata.packages) {
    $hasCustomBuild = @($package.targets | Where-Object { $_.kind -contains 'custom-build' }).Count -gt 0
    if (-not $hasCustomBuild) { continue }
    $key = "$($package.name)|$($package.version)"
    if ($observedBuildKeys.ContainsKey($key)) {
        throw 'Cargo metadata contains a duplicate custom build package'
    }
    $observedBuildKeys[$key] = $true
}
if ($observedBuildKeys.Count -ne $declaredBuildKeys.Count) {
    throw 'custom build package inventory count changed'
}
foreach ($key in $observedBuildKeys.Keys) {
    if (-not $declaredBuildKeys.ContainsKey($key)) {
        throw 'custom build package inventory drift detected'
    }
}

$declaredBuildSources = @($buildSourceInventory.entries)
if ($declaredBuildSources.Count -ne $declaredBuildKeys.Count -or
    $buildSourceInventory.entry_count -ne $declaredBuildSources.Count) {
    throw 'custom build source inventory count changed'
}
$declaredBuildSourceByKey = @{}
foreach ($entry in $declaredBuildSources) {
    if ($entry.name -notmatch '^[a-zA-Z0-9_-]+$' -or
        [string]::IsNullOrWhiteSpace($entry.version) -or
        $entry.entry_sha256 -notmatch '^[a-f0-9]{64}$' -or
        $entry.process_surface -isnot [bool] -or
        $entry.network_surface -isnot [bool] -or
        $entry.include_surface -isnot [bool]) {
        throw 'custom build source inventory entry is invalid'
    }
    $key = "$($entry.name)|$($entry.version)"
    if ($declaredBuildSourceByKey.ContainsKey($key)) {
        throw 'custom build source inventory contains a duplicate'
    }
    if (-not $declaredBuildKeys.ContainsKey($key)) {
        throw 'custom build source inventory contains an unknown package'
    }
    if ($entry.network_surface) {
        throw 'custom build source inventory violates the network surface policy'
    }
    $declaredIncludes = @($entry.included_sources | Where-Object { $null -ne $_ })
    if ($entry.include_surface -ne ($declaredIncludes.Count -gt 0)) {
        throw 'custom build include source inventory is incomplete'
    }
    $declaredIncludeNames = @{}
    foreach ($includedSource in $declaredIncludes) {
        if ($includedSource.relative_path -notmatch '^[a-zA-Z0-9._/-]+$' -or
            $includedSource.relative_path -match '(^|/)\.\.(/|$)' -or
            $includedSource.sha256 -notmatch '^[a-f0-9]{64}$') {
            throw 'custom build included source entry is invalid'
        }
        if ($declaredIncludeNames.ContainsKey($includedSource.relative_path)) {
            throw 'custom build included source inventory contains a duplicate'
        }
        $declaredIncludeNames[$includedSource.relative_path] = $true
    }
    $declaredModules = @($entry.module_sources | Where-Object { $null -ne $_ })
    $declaredModuleNames = @{}
    foreach ($moduleSource in $declaredModules) {
        if ($moduleSource.relative_path -notmatch '^[a-zA-Z0-9._/-]+$' -or
            $moduleSource.relative_path -match '(^|/)\.\.(/|$)' -or
            $moduleSource.sha256 -notmatch '^[a-f0-9]{64}$') {
            throw 'custom build module source entry is invalid'
        }
        if ($declaredModuleNames.ContainsKey($moduleSource.relative_path)) {
            throw 'custom build module source inventory contains a duplicate'
        }
        $declaredModuleNames[$moduleSource.relative_path] = $true
    }
    $declaredBuildSourceByKey[$key] = $entry
}

$processSurfaceCount = 0
$includeSurfaceCount = 0
$includedSourceCount = 0
$moduleSurfaceCount = 0
$moduleSourceCount = 0
$moduleProcessSurfaceCount = 0
foreach ($package in $metadata.packages) {
    $customBuildTargets = @($package.targets | Where-Object { $_.kind -contains 'custom-build' })
    if ($customBuildTargets.Count -eq 0) { continue }
    if ($customBuildTargets.Count -ne 1) {
        throw 'custom build package has an ambiguous entry target'
    }
    $key = "$($package.name)|$($package.version)"
    $declaredSource = $declaredBuildSourceByKey[$key]
    if ($null -eq $declaredSource) {
        throw 'custom build source inventory drift detected'
    }
    $entryPath = $customBuildTargets[0].src_path
    if (-not (Test-Path -LiteralPath $entryPath -PathType Leaf)) {
        throw 'custom build entry source is missing'
    }
    $entryHash = (Get-FileHash -LiteralPath $entryPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $entryText = Get-Content -LiteralPath $entryPath -Raw
    $processSurface = [bool]($entryText -match $processSurfacePattern)
    $networkSurface = [bool]($entryText -match $networkSurfacePattern)
    $includeSurface = [bool]($entryText -match
        '(?m)\b(?:include|include_str|include_bytes)!\s*\(')
    if ($entryHash -ne $declaredSource.entry_sha256 -or
        $processSurface -ne $declaredSource.process_surface -or
        $networkSurface -ne $declaredSource.network_surface -or
        $includeSurface -ne $declaredSource.include_surface) {
        throw 'custom build entry source or behavior surface drift detected'
    }
    if ($networkSurface) {
        throw 'custom build entry exposes a denied network primitive'
    }
    $allIncludeMatches = @([regex]::Matches(
        $entryText,
        '(?m)\b(?:include|include_str|include_bytes)!\s*\('))
    $staticIncludeMatches = @([regex]::Matches(
        $entryText,
        '(?m)\binclude!\s*\(\s*"([a-zA-Z0-9._/-]+)"\s*\)'))
    $declaredIncludes = @($declaredSource.included_sources | Where-Object { $null -ne $_ })
    if ($allIncludeMatches.Count -ne $staticIncludeMatches.Count -or
        $staticIncludeMatches.Count -ne $declaredIncludes.Count) {
        throw 'custom build include source is dynamic or inventory drifted'
    }
    $declaredIncludeByName = @{}
    foreach ($includedSource in $declaredIncludes) {
        $declaredIncludeByName[$includedSource.relative_path] = $includedSource
    }
    $entryDirectory = Split-Path -Parent $entryPath
    $packageRoot = [IO.Path]::GetFullPath((Split-Path -Parent $package.manifest_path))
    $rootPrefix = $packageRoot.TrimEnd([IO.Path]::DirectorySeparatorChar,
        [IO.Path]::AltDirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $pathComparison = if ($IsWindows) {
        [StringComparison]::OrdinalIgnoreCase
    } else {
        [StringComparison]::Ordinal
    }
    foreach ($includeMatch in $staticIncludeMatches) {
        $relativePath = $includeMatch.Groups[1].Value
        $declaredInclude = $declaredIncludeByName[$relativePath]
        if ($null -eq $declaredInclude) {
            throw 'custom build included source inventory drift detected'
        }
        $includedPath = [IO.Path]::GetFullPath((Join-Path $entryDirectory $relativePath))
        if (-not $includedPath.StartsWith($rootPrefix, $pathComparison) -or
            -not (Test-Path -LiteralPath $includedPath -PathType Leaf)) {
            throw 'custom build included source escapes the package boundary or is missing'
        }
        $includedHash = (Get-FileHash -LiteralPath $includedPath -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($includedHash -ne $declaredInclude.sha256) {
            throw 'custom build included source hash drift detected'
        }
        $includedSourceCount++
    }
    $declaredModules = @($declaredSource.module_sources | Where-Object { $null -ne $_ })
    $declaredModuleByName = @{}
    foreach ($moduleSource in $declaredModules) {
        $declaredModuleByName[$moduleSource.relative_path] = $moduleSource
    }
    $observedModuleNames = @{}
    $entryFullPath = [IO.Path]::GetFullPath($entryPath)
    $moduleQueue = [Collections.Generic.Queue[string]]::new()
    $modulePathComparer = if ($IsWindows) {
        [StringComparer]::OrdinalIgnoreCase
    } else {
        [StringComparer]::Ordinal
    }
    $visitedModuleSources = [Collections.Generic.HashSet[string]]::new($modulePathComparer)
    $moduleQueue.Enqueue($entryFullPath)
    [void]$visitedModuleSources.Add($entryFullPath)
    while ($moduleQueue.Count -gt 0) {
        $moduleParentPath = $moduleQueue.Dequeue()
        $moduleParentText = Get-Content -LiteralPath $moduleParentPath -Raw
        if (-not [string]::Equals($moduleParentPath, $entryFullPath, $pathComparison)) {
            if ($moduleParentText -match $networkSurfacePattern) {
                throw 'custom build module source exposes a denied network primitive'
            }
            if ($moduleParentText -match $processSurfacePattern) {
                $moduleProcessSurfaceCount++
            }
        }
        $moduleMatches = @([regex]::Matches($moduleParentText, $moduleDeclarationPattern))
        foreach ($moduleMatch in $moduleMatches) {
            $moduleName = $moduleMatch.Groups['name'].Value
            $moduleAttributes = $moduleMatch.Groups['attrs'].Value
            $pathAttributeOccurrences = @([regex]::Matches(
                $moduleAttributes,
                '(?m)#\s*\[\s*path\s*='))
            $staticPathAttribute = [regex]::Match(
                $moduleAttributes,
                '(?m)#\s*\[\s*path\s*=\s*"(?<path>[a-zA-Z0-9._/-]+)"\s*\]')
            if ($pathAttributeOccurrences.Count -ne $(if ($staticPathAttribute.Success) { 1 } else { 0 })) {
                throw 'custom build module uses an unsupported path override'
            }
            if ($staticPathAttribute.Success) {
                if ([string]::Equals($moduleParentPath, $entryFullPath, $pathComparison)) {
                    throw 'custom build entry uses an unreviewed module path override'
                }
                $moduleCandidates = @((Join-Path `
                        (Split-Path -Parent $moduleParentPath) `
                        $staticPathAttribute.Groups['path'].Value))
            } else {
                $moduleBase = if ([string]::Equals(
                        $moduleParentPath, $entryFullPath, $pathComparison)) {
                    Split-Path -Parent $moduleParentPath
                } elseif ([IO.Path]::GetFileName($moduleParentPath) -eq 'mod.rs') {
                    Split-Path -Parent $moduleParentPath
                } else {
                    Join-Path `
                        (Split-Path -Parent $moduleParentPath) `
                        ([IO.Path]::GetFileNameWithoutExtension($moduleParentPath))
                }
                $moduleCandidates = @(@(
                        (Join-Path $moduleBase "$moduleName.rs"),
                        (Join-Path (Join-Path $moduleBase $moduleName) 'mod.rs')) |
                    Where-Object { Test-Path -LiteralPath $_ -PathType Leaf })
            }
            if ($moduleCandidates.Count -ne 1 -or
                -not (Test-Path -LiteralPath $moduleCandidates[0] -PathType Leaf)) {
                throw 'custom build module source resolution is missing or ambiguous'
            }
            $modulePath = [IO.Path]::GetFullPath($moduleCandidates[0])
            if (-not $modulePath.StartsWith($rootPrefix, $pathComparison)) {
                throw 'custom build module source escapes the package boundary'
            }
            if (-not $visitedModuleSources.Add($modulePath)) {
                continue
            }
            $moduleQueue.Enqueue($modulePath)
            $moduleRelativePath = [IO.Path]::GetRelativePath($packageRoot, $modulePath).
                Replace('\', '/')
            $observedModuleNames[$moduleRelativePath] = $true
            $declaredModule = $declaredModuleByName[$moduleRelativePath]
            if ($null -eq $declaredModule) {
                throw 'custom build module source inventory drift detected'
            }
            $moduleHash = (Get-FileHash -LiteralPath $modulePath -Algorithm SHA256).Hash.
                ToLowerInvariant()
            if ($moduleHash -ne $declaredModule.sha256) {
                throw 'custom build module source hash drift detected'
            }
            $moduleSourceCount++
        }
    }
    if ($observedModuleNames.Count -ne $declaredModules.Count) {
        throw 'custom build module source inventory drift detected'
    }
    if ($processSurface) { $processSurfaceCount++ }
    if ($includeSurface) { $includeSurfaceCount++ }
    if ($declaredModules.Count -gt 0) { $moduleSurfaceCount++ }
}

$observed = @($metadata.packages | Where-Object { -not [string]::IsNullOrWhiteSpace($_.links) })
$observedKeys = @{}
foreach ($package in $observed) {
    $key = "$($package.name)|$($package.version)|$($package.links)"
    if ($observedKeys.ContainsKey($key)) { throw 'Cargo metadata contains a duplicate linked package' }
    $observedKeys[$key] = $true
}
if ($observedKeys.Count -ne $declaredKeys.Count) { throw 'linked package inventory count changed' }
foreach ($key in $observedKeys.Keys) {
    if (-not $declaredKeys.ContainsKey($key)) { throw 'linked package inventory drift detected' }
}

$nativeFileCount = 0L
$nativeTotalBytes = 0L
$buildSupportFileCount = 0L
$buildSupportTotalBytes = 0L
foreach ($declaredNativeSource in $declaredNativeSources) {
    $matchingPackages = @($metadata.packages | Where-Object {
            $_.name -eq $declaredNativeSource.name -and
            $_.version -eq $declaredNativeSource.version
        })
    if ($matchingPackages.Count -ne 1) {
        throw 'native source package resolution is missing or ambiguous'
    }
    $packageRoot = [IO.Path]::GetFullPath(
        (Split-Path -Parent $matchingPackages[0].manifest_path))
    $nativeSummary = Get-SourceTreeSummary `
        -Root $packageRoot `
        -Extensions $expectedNativeExtensions `
        -ExactNames @() `
        -MaximumFileCount $nativeSourceInventory.maximum_file_count_per_tree `
        -MaximumFileBytes $nativeSourceInventory.maximum_file_bytes `
        -MaximumTotalBytes $nativeSourceInventory.maximum_total_bytes_per_tree
    $buildSupportSummary = Get-SourceTreeSummary `
        -Root $packageRoot `
        -Extensions $expectedBuildSupportExtensions `
        -ExactNames $expectedBuildSupportNames `
        -MaximumFileCount $nativeSourceInventory.maximum_file_count_per_tree `
        -MaximumFileBytes $nativeSourceInventory.maximum_file_bytes `
        -MaximumTotalBytes $nativeSourceInventory.maximum_total_bytes_per_tree
    if ($nativeSummary.FileCount -ne $declaredNativeSource.native_file_count -or
        $nativeSummary.TotalBytes -ne $declaredNativeSource.native_total_bytes -or
        $nativeSummary.TreeSha256 -ne $declaredNativeSource.native_tree_sha256 -or
        $buildSupportSummary.FileCount -ne $declaredNativeSource.build_support_file_count -or
        $buildSupportSummary.TotalBytes -ne $declaredNativeSource.build_support_total_bytes -or
        $buildSupportSummary.TreeSha256 -ne $declaredNativeSource.build_support_tree_sha256) {
        throw 'linked package vendored native source inventory drift detected'
    }
    $nativeFileCount += $nativeSummary.FileCount
    $nativeTotalBytes += $nativeSummary.TotalBytes
    $buildSupportFileCount += $buildSupportSummary.FileCount
    $buildSupportTotalBytes += $buildSupportSummary.TotalBytes
}

$sourceRoots = @((Join-Path $rust 'crates'), (Join-Path $rust 'fuzz\fuzz_targets'))
$rustSources = @($sourceRoots | Where-Object { Test-Path -LiteralPath $_ -PathType Container } |
    ForEach-Object { Get-ChildItem -LiteralPath $_ -Recurse -File -Filter '*.rs' })
if ($rustSources.Count -eq 0) { throw 'workspace Rust source inventory is empty' }
foreach ($source in $rustSources) {
    $content = Get-Content -LiteralPath $source.FullName -Raw
    if ($content -match '(?m)\bunsafe\s*(?:\{|fn\b|impl\b|trait\b|extern\b)' -or
        $content -match '(?m)\bextern\s+"(?:C|system)"') {
        throw 'workspace unsafe or native extern boundary requires explicit review'
    }
}
$crateRoots = @($rustSources | Where-Object {
    $_.Name -in @('lib.rs', 'main.rs') -or $_.DirectoryName -like '*\src\bin' -or
    $_.DirectoryName -like '*\fuzz_targets'
})
if ($crateRoots.Count -eq 0) { throw 'workspace crate root inventory is empty' }
foreach ($crateRoot in $crateRoots) {
    $content = Get-Content -LiteralPath $crateRoot.FullName -Raw
    if ($content -notmatch '(?m)^#!\[forbid\(unsafe_code\)\]\s*$') {
        throw 'workspace crate root does not compile with unsafe code forbidden'
    }
}

if ($VerifyReleaseBinary) {
    if (-not $IsWindows) { throw 'release binary import verification requires Windows' }
    Push-Location $rust
    try {
        & cargo build --release --locked --offline --bin tastegeo-server *> $null
        if ($LASTEXITCODE -ne 0) { throw 'locked offline release server build failed' }
    } finally {
        Pop-Location
    }
    $binary = Join-Path $rust 'target\release\tastegeo-server.exe'
    if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
        throw 'release server binary is missing'
    }
    $reader = Get-Command 'llvm-readobj.exe' -ErrorAction SilentlyContinue
    if (-not $reader) { throw 'PE import reader is missing' }
    $readOutput = (& $reader.Source --coff-imports $binary 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0) { throw 'PE import inspection failed' }
    $observedImports = @($readOutput -split "`r?`n" | Where-Object { $_ -match '^\s*Name:' } |
        ForEach-Object { ($_ -split ':', 2)[1].Trim().ToUpperInvariant() } | Sort-Object -Unique)
    $rawDeclaredImports = @($inventory.windows_release_imports | ForEach-Object {
        if ($_ -notmatch '^[A-Z0-9_.-]+\.DLL$') { throw 'Windows release import inventory is invalid' }
        $_.ToUpperInvariant()
    })
    $declaredImports = @($rawDeclaredImports | Sort-Object -Unique)
    if ($declaredImports.Count -ne $rawDeclaredImports.Count) {
        throw 'Windows release import inventory contains a duplicate'
    }
    if ($observedImports.Count -ne $declaredImports.Count) {
        throw 'Windows release import inventory count changed'
    }
    if (@(Compare-Object $declaredImports $observedImports).Count -ne 0) {
        throw 'Windows release import inventory drift detected'
    }
    Write-Output "UNSAFE_FFI_RELEASE_IMPORT_COUNT=$($observedImports.Count)"
    Write-Output 'UNSAFE_FFI_RELEASE_BUILD_LOCKED_OFFLINE=True'
    Write-Output 'UNSAFE_FFI_RELEASE_IMPORT_GATE=PASS'
}

Write-Output "UNSAFE_FFI_WORKSPACE_SOURCE_COUNT=$($rustSources.Count)"
Write-Output "UNSAFE_FFI_CRATE_ROOT_COUNT=$($crateRoots.Count)"
Write-Output 'UNSAFE_FFI_WORKSPACE_UNSAFE_COUNT=0'
Write-Output "UNSAFE_FFI_BUILD_DEPENDENCY_COUNT=$($observedBuildDependencyKeys.Count)"
Write-Output "UNSAFE_FFI_BUILD_HELPER_SOURCE_FILE_COUNT=$buildHelperFileCount"
Write-Output "UNSAFE_FFI_BUILD_HELPER_SOURCE_TOTAL_BYTES=$buildHelperTotalBytes"
Write-Output "UNSAFE_FFI_BUILD_HELPER_PROCESS_SURFACE_FILE_COUNT=$buildHelperProcessSurfaceFileCount"
Write-Output "UNSAFE_FFI_BUILD_HELPER_NETWORK_SURFACE_FILE_COUNT=$buildHelperNetworkSurfaceFileCount"
Write-Output 'UNSAFE_FFI_BUILD_HELPER_SOURCE_GATE=PASS'
Write-Output "UNSAFE_FFI_CUSTOM_BUILD_PACKAGE_COUNT=$($observedBuildKeys.Count)"
Write-Output "UNSAFE_FFI_CUSTOM_BUILD_SOURCE_COUNT=$($declaredBuildSources.Count)"
Write-Output "UNSAFE_FFI_CUSTOM_BUILD_PROCESS_SURFACE_COUNT=$processSurfaceCount"
Write-Output 'UNSAFE_FFI_CUSTOM_BUILD_NETWORK_SURFACE_COUNT=0'
Write-Output "UNSAFE_FFI_CUSTOM_BUILD_INCLUDE_SURFACE_COUNT=$includeSurfaceCount"
Write-Output "UNSAFE_FFI_CUSTOM_BUILD_INCLUDED_SOURCE_COUNT=$includedSourceCount"
Write-Output "UNSAFE_FFI_CUSTOM_BUILD_MODULE_SURFACE_COUNT=$moduleSurfaceCount"
Write-Output "UNSAFE_FFI_CUSTOM_BUILD_MODULE_SOURCE_COUNT=$moduleSourceCount"
Write-Output "UNSAFE_FFI_CUSTOM_BUILD_MODULE_PROCESS_SURFACE_COUNT=$moduleProcessSurfaceCount"
Write-Output 'UNSAFE_FFI_CUSTOM_BUILD_MODULE_NETWORK_SURFACE_COUNT=0'
Write-Output 'UNSAFE_FFI_CUSTOM_BUILD_SOURCE_GATE=PASS'
Write-Output "UNSAFE_FFI_LINKED_PACKAGE_COUNT=$($observedKeys.Count)"
Write-Output "UNSAFE_FFI_NATIVE_SOURCE_FILE_COUNT=$nativeFileCount"
Write-Output "UNSAFE_FFI_NATIVE_SOURCE_TOTAL_BYTES=$nativeTotalBytes"
Write-Output "UNSAFE_FFI_NATIVE_BUILD_SUPPORT_FILE_COUNT=$buildSupportFileCount"
Write-Output "UNSAFE_FFI_NATIVE_BUILD_SUPPORT_TOTAL_BYTES=$buildSupportTotalBytes"
Write-Output 'UNSAFE_FFI_NATIVE_SOURCE_GATE=PASS'
Write-Output 'UNSAFE_FFI_INVENTORY_GATE=PASS'
