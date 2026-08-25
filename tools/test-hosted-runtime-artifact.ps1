param(
    [string]$ArchivePath,
    [string]$EvidenceDirectory,
    [string]$ExpectedSourceCommit,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$maximumArchiveBytes = 1024L * 1024L * 1024L
$maximumEntryCount = 10000
$maximumEntryNameBytes = 4096
$maximumManifestBytes = 1024L * 1024L
$maximumConfigBytes = 1024L * 1024L
$maximumJsonBytes = 16L * 1024L * 1024L
$maximumLayerEntryCount = 100000
$maximumRuntimeBinaryBytes = 256L * 1024L * 1024L
$maximumRuntimeCaBundleBytes = 16L * 1024L * 1024L
$runtimeBinaryPath = 'usr/local/bin/geoserver-rs'
$runtimeCaBundlePath = 'etc/ssl/certs/ca-certificates.crt'
$runtimeUserId = 10001
$runtimeGroupId = 10001
$runtimePathValue = '/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin'
$evidenceVerifier = Join-Path $PSScriptRoot 'test-hosted-network-build-evidence.ps1'

function Test-SafeTarEntryName {
    param([Parameter(Mandatory)] [string]$Name)

    if ([string]::IsNullOrWhiteSpace($Name) -or
        [Text.Encoding]::UTF8.GetByteCount($Name) -gt $maximumEntryNameBytes -or
        $Name.StartsWith('/') -or
        $Name.Contains('\') -or
        $Name -match '[\x00-\x1f\x7f]' -or
        $Name -match '^[A-Za-z]:' -or
        @($Name.TrimEnd('/').Split('/') | Where-Object { $_ -in @('', '.', '..') }).Count -ne 0) {
        throw 'runtime image archive contains an unsafe entry name'
    }
}

function Get-StreamSha256 {
    param(
        [Parameter(Mandatory)] [IO.Stream]$Stream,
        [long]$MaximumBytes = [long]::MaxValue,
        [switch]$Capture
    )

    $hasher = [Security.Cryptography.IncrementalHash]::CreateHash(
        [Security.Cryptography.HashAlgorithmName]::SHA256)
    $memory = if ($Capture) { [IO.MemoryStream]::new() } else { $null }
    $buffer = [byte[]]::new(64 * 1024)
    $total = 0L
    try {
        while (($read = $Stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
            $total += [long]$read
            if ($total -gt $MaximumBytes) {
                throw 'runtime image archive entry exceeds its bounded size'
            }
            $hasher.AppendData($buffer, 0, $read)
            if ($Capture) {
                $memory.Write($buffer, 0, $read)
            }
        }
        [pscustomobject]@{
            Length = $total
            Sha256 = [Convert]::ToHexString($hasher.GetHashAndReset()).ToLowerInvariant()
            Bytes = if ($Capture) { $memory.ToArray() } else { $null }
        }
    } finally {
        $hasher.Dispose()
        if ($null -ne $memory) { $memory.Dispose() }
    }
}

function Test-ZeroFilledTarRemainder {
    param([Parameter(Mandatory)] [IO.Stream]$Stream)

    $buffer = [byte[]]::new(64 * 1024)
    while (($read = $Stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
        for ($index = 0; $index -lt $read; $index++) {
            if ($buffer[$index] -ne 0) {
                throw 'runtime image archive contains trailing nonzero payload'
            }
        }
    }
}

function Test-JsonElementHasUniqueKeys {
    param(
        [Parameter(Mandatory)] [System.Text.Json.JsonElement]$Element,
        [int]$Depth = 0
    )

    if ($Depth -gt 64) { throw 'runtime image JSON nesting exceeds the limit' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) {
                throw 'runtime image JSON contains a duplicate object key'
            }
            Test-JsonElementHasUniqueKeys -Element $property.Value -Depth ($Depth + 1)
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        foreach ($item in $Element.EnumerateArray()) {
            Test-JsonElementHasUniqueKeys -Element $item -Depth ($Depth + 1)
        }
    }
}

function Test-JsonHasUniqueKeys {
    param([Parameter(Mandatory)] [byte[]]$Bytes)

    try {
        $strictUtf8 = [Text.UTF8Encoding]::new($false, $true)
        $text = $strictUtf8.GetString($Bytes)
        $options = [System.Text.Json.JsonDocumentOptions]::new()
        $options.MaxDepth = 64
        $document = [System.Text.Json.JsonDocument]::Parse($text, $options)
        try {
            Test-JsonElementHasUniqueKeys -Element $document.RootElement
        } finally {
            $document.Dispose()
        }
    } catch {
        if ($_.Exception.Message -eq 'runtime image JSON contains a duplicate object key' -or
            $_.Exception.Message -eq 'runtime image JSON nesting exceeds the limit') {
            throw
        }
        throw 'runtime image JSON is invalid or is not strict UTF-8'
    }
}

function Test-RuntimeFileAccess {
    param(
        [Parameter(Mandatory)] [System.Formats.Tar.TarEntry]$Entry,
        [switch]$RequireExecute
    )

    $mode = [int]$Entry.Mode
    if ([int]$Entry.Uid -eq $runtimeUserId) {
        $readMask = 256
        $executeMask = 64
    } elseif ([int]$Entry.Gid -eq $runtimeGroupId) {
        $readMask = 32
        $executeMask = 8
    } else {
        $readMask = 4
        $executeMask = 1
    }
    if (($mode -band $readMask) -eq 0 -or
        ($RequireExecute -and ($mode -band $executeMask) -eq 0)) {
        throw 'runtime image file is inaccessible to the configured numeric identity'
    }
}

function Get-BoundedTarEntryBytes {
    param(
        [Parameter(Mandatory)] [string]$Archive,
        [Parameter(Mandatory)] [string]$EntryName,
        [long]$MaximumBytes = $maximumConfigBytes
    )

    Test-SafeTarEntryName -Name $EntryName
    $stream = [IO.File]::Open($Archive, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    $reader = [System.Formats.Tar.TarReader]::new($stream, $false)
    try {
        while ($null -ne ($entry = $reader.GetNextEntry($false))) {
            if ($entry.Name -ne $EntryName) {
                continue
            }
            if ($entry.EntryType -notin @(
                    [System.Formats.Tar.TarEntryType]::RegularFile,
                    [System.Formats.Tar.TarEntryType]::V7RegularFile) -or
                $entry.Length -lt 0 -or $entry.Length -gt $MaximumBytes -or
                $null -eq $entry.DataStream) {
                throw 'runtime image archive referenced payload is invalid'
            }
            $result = Get-StreamSha256 `
                -Stream $entry.DataStream `
                -MaximumBytes $MaximumBytes `
                -Capture
            if ($result.Length -ne $entry.Length) {
                throw 'runtime image archive referenced payload is truncated'
            }
            return $result.Bytes
        }
    } finally {
        $reader.Dispose()
        $stream.Dispose()
    }
    throw 'runtime image archive referenced payload is missing'
}

function Test-RuntimeLayerFilesystem {
    param(
        [Parameter(Mandatory)] [string]$Archive,
        [Parameter(Mandatory)] [string[]]$Layers,
        [Parameter(Mandatory)] [string]$ExpectedSha256,
        [Parameter(Mandatory)] [string]$ExpectedCaBundleSha256
    )

    $activeBinarySha256 = $null
    $activeCaBundleSha256 = $null
    $nestedEntryCount = 0
    foreach ($layerName in $Layers) {
        $layerFound = $false
        $layerClearsBinary = $false
        $layerClearsCaBundle = $false
        $layerBinaryAdded = $false
        $layerBinarySha256 = $null
        $layerCaBundleAdded = $false
        $layerCaBundleSha256 = $null
        $stream = [IO.File]::Open($Archive, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
        $reader = [System.Formats.Tar.TarReader]::new($stream, $false)
        try {
            while ($null -ne ($entry = $reader.GetNextEntry($false))) {
                if ($entry.Name -ne $layerName) { continue }
                $layerFound = $true
                if ($entry.EntryType -notin @(
                        [System.Formats.Tar.TarEntryType]::RegularFile,
                        [System.Formats.Tar.TarEntryType]::V7RegularFile) -or
                    $entry.Length -lt 0 -or $entry.Length -gt $maximumArchiveBytes -or
                    $null -eq $entry.DataStream) {
                    throw 'runtime image layer payload is invalid'
                }
                $layerReader = [System.Formats.Tar.TarReader]::new($entry.DataStream, $true)
                $layerBinaryOperationSeen = $false
                $layerCaOperationSeen = $false
                try {
                    while ($null -ne ($layerEntry = $layerReader.GetNextEntry($false))) {
                        $nestedEntryCount++
                        if ($nestedEntryCount -gt $maximumLayerEntryCount) {
                            throw 'runtime image nested layer entry count exceeds the limit'
                        }
                        $normalizedName = $layerEntry.Name
                        while ($normalizedName.StartsWith('./', [StringComparison]::Ordinal)) {
                            $normalizedName = $normalizedName.Substring(2)
                        }
                        if ([string]::IsNullOrEmpty($normalizedName) -and
                            $layerEntry.EntryType -in @(
                                [System.Formats.Tar.TarEntryType]::Directory,
                                [System.Formats.Tar.TarEntryType]::DirectoryList)) {
                            continue
                        }
                        Test-SafeTarEntryName -Name $normalizedName
                        if ($normalizedName -in @('usr', 'usr/local', 'usr/local/bin') -and
                            $layerEntry.EntryType -notin @(
                                [System.Formats.Tar.TarEntryType]::Directory,
                                [System.Formats.Tar.TarEntryType]::DirectoryList)) {
                            throw 'runtime image server binary ancestor is not a directory'
                        }
                        if ($normalizedName -in @('etc', 'etc/ssl', 'etc/ssl/certs') -and
                            $layerEntry.EntryType -notin @(
                                [System.Formats.Tar.TarEntryType]::Directory,
                                [System.Formats.Tar.TarEntryType]::DirectoryList)) {
                            throw 'runtime image CA bundle ancestor is not a directory'
                        }
                        if ($normalizedName -in @(
                                '.wh.usr', 'usr/.wh.local', 'usr/local/.wh.bin',
                                '.wh..wh..opq', 'usr/.wh..wh..opq', 'usr/local/.wh..wh..opq',
                                'usr/local/bin/.wh..wh..opq')) {
                            $layerClearsBinary = $true
                        }
                        if ($normalizedName -in @(
                                '.wh.etc', 'etc/.wh.ssl', 'etc/ssl/.wh.certs',
                                '.wh..wh..opq', 'etc/.wh..wh..opq', 'etc/ssl/.wh..wh..opq',
                                'etc/ssl/certs/.wh..wh..opq')) {
                            $layerClearsCaBundle = $true
                        }
                        $isBinaryTarget = $normalizedName -eq $runtimeBinaryPath
                        $isBinaryWhiteout = $normalizedName -eq 'usr/local/bin/.wh.geoserver-rs'
                        if ($isBinaryTarget -or $isBinaryWhiteout) {
                            if ($layerBinaryOperationSeen) {
                                throw 'runtime image layer contains duplicate binary operations'
                            }
                            $layerBinaryOperationSeen = $true
                            if ($isBinaryWhiteout) {
                                $layerClearsBinary = $true
                                continue
                            }
                            if ($layerEntry.EntryType -notin @(
                                    [System.Formats.Tar.TarEntryType]::RegularFile,
                                    [System.Formats.Tar.TarEntryType]::V7RegularFile) -or
                                $layerEntry.Length -le 0 -or
                                $layerEntry.Length -gt $maximumRuntimeBinaryBytes -or
                                $null -eq $layerEntry.DataStream) {
                                throw 'runtime image server binary entry is invalid'
                            }
                            Test-RuntimeFileAccess -Entry $layerEntry -RequireExecute
                            $binary = Get-StreamSha256 `
                                -Stream $layerEntry.DataStream `
                                -MaximumBytes $maximumRuntimeBinaryBytes
                            if ($binary.Length -ne $layerEntry.Length) {
                                throw 'runtime image server binary entry is truncated'
                            }
                            $layerBinaryAdded = $true
                            $layerBinarySha256 = $binary.Sha256
                            continue
                        }
                        $isCaTarget = $normalizedName -eq $runtimeCaBundlePath
                        $isCaWhiteout = $normalizedName -eq 'etc/ssl/certs/.wh.ca-certificates.crt'
                        if (-not $isCaTarget -and -not $isCaWhiteout) { continue }
                        if ($layerCaOperationSeen) {
                            throw 'runtime image layer contains duplicate CA bundle operations'
                        }
                        $layerCaOperationSeen = $true
                        if ($isCaWhiteout) {
                            $layerClearsCaBundle = $true
                            continue
                        }
                        if ($layerEntry.EntryType -notin @(
                                [System.Formats.Tar.TarEntryType]::RegularFile,
                                [System.Formats.Tar.TarEntryType]::V7RegularFile) -or
                            $layerEntry.Length -le 0 -or
                            $layerEntry.Length -gt $maximumRuntimeCaBundleBytes -or
                            $null -eq $layerEntry.DataStream) {
                            throw 'runtime image CA bundle entry is invalid'
                        }
                        Test-RuntimeFileAccess -Entry $layerEntry
                        $caBundle = Get-StreamSha256 `
                            -Stream $layerEntry.DataStream `
                            -MaximumBytes $maximumRuntimeCaBundleBytes `
                            -Capture
                        if ($caBundle.Length -ne $layerEntry.Length) {
                            throw 'runtime image CA bundle entry is truncated'
                        }
                        $caText = [Text.Encoding]::ASCII.GetString($caBundle.Bytes)
                        if (-not $caText.Contains('-----BEGIN CERTIFICATE-----') -or
                            -not $caText.Contains('-----END CERTIFICATE-----')) {
                            throw 'runtime image CA bundle does not contain a PEM certificate'
                        }
                        $layerCaBundleAdded = $true
                        $layerCaBundleSha256 = $caBundle.Sha256
                    }
                    Test-ZeroFilledTarRemainder -Stream $entry.DataStream
                } finally {
                    $layerReader.Dispose()
                }
                break
            }
        } finally {
            $reader.Dispose()
            $stream.Dispose()
        }
        if (-not $layerFound) { throw 'runtime image referenced layer is missing' }
        if ($layerClearsBinary) { $activeBinarySha256 = $null }
        if ($layerBinaryAdded) { $activeBinarySha256 = $layerBinarySha256 }
        if ($layerClearsCaBundle) { $activeCaBundleSha256 = $null }
        if ($layerCaBundleAdded) { $activeCaBundleSha256 = $layerCaBundleSha256 }
    }
    if ($activeBinarySha256 -ne $ExpectedSha256) {
        throw 'runtime image server binary does not match the build evidence'
    }
    if ($activeCaBundleSha256 -ne $ExpectedCaBundleSha256) {
        throw 'runtime image final CA bundle does not match the build evidence'
    }
}

function Test-RuntimeArtifact {
    param(
        [Parameter(Mandatory)] [string]$Archive,
        [Parameter(Mandatory)] [string]$Evidence,
        [Parameter(Mandatory)] [string]$ExpectedCommit,
        [scriptblock]$BeforeFinalIdentityCheck
    )

    if ($ExpectedCommit -notmatch '^[a-f0-9]{40}$') {
        throw 'expected source commit is invalid'
    }
    if (-not (Test-Path -LiteralPath $Archive -PathType Leaf)) {
        throw 'runtime image archive is missing'
    }
    $archiveInfo = Get-Item -LiteralPath $Archive
    if ($archiveInfo.Length -le 0 -or $archiveInfo.Length -gt $maximumArchiveBytes) {
        throw 'runtime image archive size is invalid'
    }
    if (-not (Test-Path -LiteralPath $Evidence -PathType Container)) {
        throw 'runtime image evidence directory is missing'
    }

    $archiveLease = [IO.File]::Open(
        $Archive,
        [IO.FileMode]::Open,
        [IO.FileAccess]::Read,
        [IO.FileShare]::Read)
    $evidenceLease = $null
    try {

    $summaryPath = Join-Path $Evidence 'network-isolated-build.json'
    if (-not (Test-Path -LiteralPath $summaryPath -PathType Leaf)) {
        throw 'runtime image evidence summary is missing'
    }
    $summaryInfo = Get-Item -LiteralPath $summaryPath
    if ($summaryInfo.Length -le 0 -or $summaryInfo.Length -gt $maximumConfigBytes) {
        throw 'runtime image evidence summary size is invalid'
    }
    $summarySha256 = (Get-FileHash -LiteralPath $summaryPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $evidenceLease = [IO.File]::Open(
        $summaryPath,
        [IO.FileMode]::Open,
        [IO.FileAccess]::Read,
        [IO.FileShare]::Read)

    $verificationOutput = & $evidenceVerifier `
        -EvidenceDirectory $Evidence `
        -ExpectedSourceCommit $ExpectedCommit 2>&1 | Out-String
    if ($verificationOutput -notmatch 'HOSTED_NETWORK_BUILD_EVIDENCE_GATE=PASS') {
        throw 'runtime image evidence contract failed'
    }
    $summary = Get-Content -LiteralPath $summaryPath -Raw | ConvertFrom-Json
    $archiveSha256 = (Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($archiveSha256 -ne $summary.runtime_archive_sha256) {
        throw 'runtime image archive digest does not match the evidence'
    }

    $entryNames = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $regularHashes = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
    $regularLengths = [Collections.Generic.Dictionary[string,long]]::new([StringComparer]::Ordinal)
    $jsonPayloads = [Collections.Generic.Dictionary[string,byte[]]]::new([StringComparer]::Ordinal)
    $manifestBytes = $null
    $jsonBytes = 0L
    $entryCount = 0
    $stream = [IO.File]::Open($Archive, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    $reader = [System.Formats.Tar.TarReader]::new($stream, $false)
    try {
        while ($null -ne ($entry = $reader.GetNextEntry($false))) {
            $entryCount++
            if ($entryCount -gt $maximumEntryCount) {
                throw 'runtime image archive entry count exceeds the limit'
            }
            Test-SafeTarEntryName -Name $entry.Name
            if (-not $entryNames.Add($entry.Name)) {
                throw 'runtime image archive contains duplicate entries'
            }
            if ($entry.EntryType -in @(
                    [System.Formats.Tar.TarEntryType]::Directory,
                    [System.Formats.Tar.TarEntryType]::DirectoryList)) {
                continue
            }
            if ($entry.EntryType -notin @(
                    [System.Formats.Tar.TarEntryType]::RegularFile,
                    [System.Formats.Tar.TarEntryType]::V7RegularFile)) {
                throw 'runtime image archive contains a non-regular payload entry'
            }
            if ($entry.Length -lt 0 -or $entry.Length -gt $maximumArchiveBytes -or
                $null -eq $entry.DataStream) {
                throw 'runtime image archive entry length is invalid'
            }
            $captureManifest = $entry.Name -eq 'manifest.json'
            $captureJson = $entry.Name.EndsWith('.json', [StringComparison]::Ordinal) -or
                $entry.Name -eq 'oci-layout'
            $maximumBytes = if ($captureManifest) { $maximumManifestBytes } elseif ($captureJson) {
                $maximumConfigBytes
            } else {
                $maximumArchiveBytes
            }
            $result = Get-StreamSha256 `
                -Stream $entry.DataStream `
                -MaximumBytes $maximumBytes `
                -Capture:$captureJson
            if ($result.Length -ne $entry.Length) {
                throw 'runtime image archive entry is truncated'
            }
            $regularHashes.Add($entry.Name, $result.Sha256)
            $regularLengths.Add($entry.Name, $result.Length)
            if ($captureJson) {
                $jsonBytes += $result.Length
                if ($jsonBytes -gt $maximumJsonBytes) {
                    throw 'runtime image archive JSON payload exceeds the aggregate limit'
                }
                $jsonPayloads.Add($entry.Name, $result.Bytes)
            }
            if ($captureManifest) {
                if ($null -ne $manifestBytes) {
                    throw 'runtime image archive contains multiple manifests'
                }
                $manifestBytes = $result.Bytes
            }
        }
        Test-ZeroFilledTarRemainder -Stream $stream
    } finally {
        $reader.Dispose()
        $stream.Dispose()
    }
    if ($entryCount -eq 0 -or $null -eq $manifestBytes) {
        throw 'runtime image archive manifest is missing'
    }

    Test-JsonHasUniqueKeys -Bytes $manifestBytes
    try {
        $manifest = @([Text.Encoding]::UTF8.GetString($manifestBytes) | ConvertFrom-Json -Depth 16)
    } catch {
        throw 'runtime image archive manifest is invalid'
    }
    if ($manifest.Count -ne 1) {
        throw 'runtime image archive must contain exactly one image manifest'
    }
    $image = $manifest[0]
    $keys = @($image.PSObject.Properties.Name)
    if ('Config' -notin $keys -or 'Layers' -notin $keys -or
        $image.Config -isnot [string] -or [string]::IsNullOrWhiteSpace($image.Config)) {
        throw 'runtime image archive manifest shape is invalid'
    }
    Test-SafeTarEntryName -Name $image.Config
    $layers = @($image.Layers)
    if ($layers.Count -eq 0 -or $layers.Count -gt 256 -or
        @($layers | Sort-Object -Unique).Count -ne $layers.Count) {
        throw 'runtime image archive layer manifest is invalid'
    }
    foreach ($layer in $layers) {
        if ($layer -isnot [string]) {
            throw 'runtime image archive layer reference is invalid'
        }
        Test-SafeTarEntryName -Name $layer
        if (-not $regularHashes.ContainsKey($layer)) {
            throw 'runtime image archive references a missing layer'
        }
    }
    if (-not $regularHashes.ContainsKey($image.Config)) {
        throw 'runtime image archive references a missing config'
    }
    $expectedImageId = 'sha256:' + $regularHashes[$image.Config]
    if ($expectedImageId -ne $summary.runtime_image_id) {
        throw 'runtime image config digest does not match the image identity'
    }
    $configBytes = if ($jsonPayloads.ContainsKey($image.Config)) {
        $jsonPayloads[$image.Config]
    } else {
        Get-BoundedTarEntryBytes `
            -Archive $Archive `
            -EntryName $image.Config `
            -MaximumBytes $maximumConfigBytes
    }
    Test-JsonHasUniqueKeys -Bytes $configBytes
    try {
        $config = [Text.Encoding]::UTF8.GetString($configBytes) |
            ConvertFrom-Json -Depth 32
    } catch {
        throw 'runtime image config is invalid'
    }
    if ($config.os -isnot [string] -or $config.os -ne 'linux' -or
        $config.architecture -isnot [string] -or $config.architecture -ne 'amd64') {
        throw 'runtime image platform contract is invalid'
    }
    if ($null -eq $config.rootfs -or $config.rootfs.type -isnot [string] -or
        $config.rootfs.type -ne 'layers') {
        throw 'runtime image config root filesystem contract is invalid'
    }
    $runtimeConfig = $config.config
    $requiredRuntimeConfigKeys = @(
        'Entrypoint', 'Env', 'ExposedPorts', 'Healthcheck', 'User', 'WorkingDir')
    $runtimeConfigKeys = if ($null -eq $runtimeConfig) {
        @()
    } else {
        @($runtimeConfig.PSObject.Properties.Name)
    }
    if ($null -eq $runtimeConfig -or
        @($requiredRuntimeConfigKeys | Where-Object { $_ -notin $runtimeConfigKeys }).Count -ne 0) {
        throw 'runtime image execution identity keys are invalid'
    }
    if ($runtimeConfig.User -isnot [string] -or $runtimeConfig.User -ne '10001:10001') {
        throw 'runtime image execution user is invalid'
    }
    if (@($runtimeConfig.Entrypoint).Count -ne 1 -or
        $runtimeConfig.Entrypoint[0] -isnot [string] -or
        $runtimeConfig.Entrypoint[0] -ne '/usr/local/bin/geoserver-rs') {
        throw 'runtime image execution entrypoint is invalid'
    }
    # Docker may encode CMD [] as either an absent property, null, or an empty
    # array. All three mean that no inherited default arguments can execute.
    $runtimeCommand = if ($runtimeConfigKeys -contains 'Cmd') { $runtimeConfig.Cmd } else { $null }
    if ($null -ne $runtimeCommand -and @($runtimeCommand).Count -ne 0) {
        throw 'runtime image execution command is invalid'
    }
    if ($runtimeConfig.WorkingDir -isnot [string] -or $runtimeConfig.WorkingDir -ne '/') {
        throw 'runtime image execution working directory is invalid'
    }
    $exposedPortKeys = @($runtimeConfig.ExposedPorts.PSObject.Properties.Name)
    if ($exposedPortKeys.Count -ne 1 -or $exposedPortKeys[0] -ne '8081/tcp') {
        throw 'runtime image exposed-port contract is invalid'
    }
    $healthTest = @($runtimeConfig.Healthcheck.Test)
    if ($healthTest.Count -ne 3 -or
        $healthTest[0] -ne 'CMD' -or
        $healthTest[1] -ne '/usr/local/bin/geoserver-rs' -or
        $healthTest[2] -ne '--health-check' -or
        $runtimeConfig.Healthcheck.Interval -isnot [long] -or
        $runtimeConfig.Healthcheck.Interval -ne 5000000000L -or
        $runtimeConfig.Healthcheck.Timeout -isnot [long] -or
        $runtimeConfig.Healthcheck.Timeout -ne 3000000000L -or
        $runtimeConfig.Healthcheck.StartPeriod -isnot [long] -or
        $runtimeConfig.Healthcheck.StartPeriod -ne 2000000000L -or
        $runtimeConfig.Healthcheck.Retries -isnot [long] -or
        $runtimeConfig.Healthcheck.Retries -ne 6) {
        throw 'runtime image healthcheck contract is invalid'
    }
    $environment = @($runtimeConfig.Env)
    if ($environment.Count -eq 0 -or $environment.Count -gt 2) {
        throw 'runtime image environment inventory is empty or unbounded'
    }
    $environmentNames = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $listenAddressFound = $false
    $pathFound = $false
    foreach ($item in $environment) {
        if ($item -isnot [string] -or $item.Length -gt 4096 -or
            $item -match '[\x00-\x1f\x7f]' -or $item -notmatch '^(?<name>[A-Z][A-Z0-9_]*)=(?<value>.*)$') {
            throw 'runtime image environment entry is invalid'
        }
        $name = $Matches.name
        if (-not $environmentNames.Add($name) -or
            $name -notin @('PATH', 'GEOSERVER_RS_LISTEN_ADDRESS')) {
            throw 'runtime image environment name is not allowed'
        }
        if ($name -eq 'GEOSERVER_RS_LISTEN_ADDRESS') {
            if ($Matches.value -ne '0.0.0.0:8081') {
                throw 'runtime image listen-address contract is invalid'
            }
            $listenAddressFound = $true
        }
        if ($name -eq 'PATH') {
            if ($Matches.value -ne $runtimePathValue) {
                throw 'runtime image PATH contract is invalid'
            }
            $pathFound = $true
        }
    }
    if (-not $listenAddressFound -or -not $pathFound) {
        throw 'runtime image required environment setting is missing'
    }
    $diffIds = @($config.rootfs.diff_ids)
    if ($diffIds.Count -ne $layers.Count) {
        throw 'runtime image layer identity cardinality is invalid'
    }
    for ($index = 0; $index -lt $layers.Count; $index++) {
        $diffId = $diffIds[$index]
        if ($diffId -isnot [string] -or $diffId -notmatch '^sha256:[a-f0-9]{64}$' -or
            $diffId -ne ('sha256:' + $regularHashes[$layers[$index]])) {
            throw 'runtime image layer bytes do not match the config identity'
        }
    }
    Test-RuntimeLayerFilesystem `
        -Archive $Archive `
        -Layers $layers `
        -ExpectedSha256 $summary.binary_sha256 `
        -ExpectedCaBundleSha256 $summary.runtime_ca_bundle_sha256

    $usesContentAddressedLayout = $image.Config.StartsWith(
        'blobs/sha256/', [StringComparison]::Ordinal)
    if ($usesContentAddressedLayout) {
        foreach ($requiredRootDocument in @('oci-layout', 'index.json')) {
            if (-not $jsonPayloads.ContainsKey($requiredRootDocument)) {
                throw 'runtime image OCI root document is missing'
            }
        }
        try {
            Test-JsonHasUniqueKeys -Bytes $jsonPayloads['oci-layout']
            Test-JsonHasUniqueKeys -Bytes $jsonPayloads['index.json']
            $layout = [Text.Encoding]::UTF8.GetString($jsonPayloads['oci-layout']) |
                ConvertFrom-Json -Depth 4
            $indexDocument = [Text.Encoding]::UTF8.GetString($jsonPayloads['index.json']) |
                ConvertFrom-Json -Depth 16
        } catch {
            throw 'runtime image OCI root document is invalid'
        }
        if ($layout.imageLayoutVersion -isnot [string] -or
            $layout.imageLayoutVersion -ne '1.0.0' -or
            $indexDocument.schemaVersion -isnot [long] -or
            $indexDocument.schemaVersion -ne 2 -or
            $indexDocument.mediaType -ne 'application/vnd.oci.image.index.v1+json') {
            throw 'runtime image OCI root contract is invalid'
        }
        $ociManifestDescriptors = @($indexDocument.manifests)
        if ($ociManifestDescriptors.Count -ne 1) {
            throw 'runtime image OCI index must contain exactly one manifest'
        }
        $ociManifestDescriptor = $ociManifestDescriptors[0]
        if ($ociManifestDescriptor.mediaType -ne 'application/vnd.oci.image.manifest.v1+json' -or
            $ociManifestDescriptor.digest -isnot [string] -or
            $ociManifestDescriptor.digest -notmatch '^sha256:[a-f0-9]{64}$' -or
            $ociManifestDescriptor.size -isnot [long] -or
            $ociManifestDescriptor.size -le 0 -or
            $ociManifestDescriptor.size -gt $maximumManifestBytes) {
            throw 'runtime image OCI manifest descriptor is invalid'
        }
        $ociManifestPath = 'blobs/sha256/' + $ociManifestDescriptor.digest.Substring(7)
        if (-not $regularHashes.ContainsKey($ociManifestPath) -or
            $regularHashes[$ociManifestPath] -ne $ociManifestDescriptor.digest.Substring(7) -or
            $regularLengths[$ociManifestPath] -ne $ociManifestDescriptor.size) {
            throw 'runtime image OCI manifest descriptor does not match its blob'
        }
        $ociManifestBytes = Get-BoundedTarEntryBytes `
            -Archive $Archive `
            -EntryName $ociManifestPath `
            -MaximumBytes $maximumManifestBytes
        Test-JsonHasUniqueKeys -Bytes $ociManifestBytes
        try {
            $ociManifest = [Text.Encoding]::UTF8.GetString($ociManifestBytes) |
                ConvertFrom-Json -Depth 16
        } catch {
            throw 'runtime image OCI manifest is invalid'
        }
        if ($ociManifest.schemaVersion -isnot [long] -or
            $ociManifest.schemaVersion -ne 2 -or
            $ociManifest.mediaType -ne 'application/vnd.oci.image.manifest.v1+json' -or
            $ociManifest.config.mediaType -ne 'application/vnd.oci.image.config.v1+json' -or
            $ociManifest.config.digest -ne $expectedImageId -or
            $ociManifest.config.size -ne $regularLengths[$image.Config]) {
            throw 'runtime image OCI config descriptor is inconsistent'
        }
        $ociLayers = @($ociManifest.layers)
        if ($ociLayers.Count -ne $layers.Count) {
            throw 'runtime image OCI layer cardinality is inconsistent'
        }
        for ($index = 0; $index -lt $layers.Count; $index++) {
            $ociLayer = $ociLayers[$index]
            if ($ociLayer.mediaType -ne 'application/vnd.oci.image.layer.v1.tar' -or
                $ociLayer.digest -ne $diffIds[$index] -or
                $ociLayer.size -ne $regularLengths[$layers[$index]] -or
                $layers[$index] -ne ('blobs/sha256/' + $ociLayer.digest.Substring(7))) {
                throw 'runtime image OCI layer descriptor is inconsistent'
            }
        }
    }

    if ($null -ne $BeforeFinalIdentityCheck) {
        & $BeforeFinalIdentityCheck
    }
    $finalArchiveInfo = Get-Item -LiteralPath $Archive
    $finalArchiveSha256 = (Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($finalArchiveInfo.Length -ne $archiveInfo.Length -or
        $finalArchiveSha256 -ne $archiveSha256) {
        throw 'runtime image archive changed during verification'
    }
    $finalSummaryInfo = Get-Item -LiteralPath $summaryPath
    $finalSummarySha256 = (Get-FileHash -LiteralPath $summaryPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($finalSummaryInfo.Length -ne $summaryInfo.Length -or
        $finalSummarySha256 -ne $summarySha256) {
        throw 'runtime image evidence changed during verification'
    }

    [pscustomobject]@{
        EntryCount = $entryCount
        LayerCount = $layers.Count
    }
    } finally {
        if ($null -ne $evidenceLease) { $evidenceLease.Dispose() }
        $archiveLease.Dispose()
    }
}

function Add-TestTarEntry {
    param(
        [Parameter(Mandatory)] [System.Formats.Tar.TarWriter]$Writer,
        [Parameter(Mandatory)] [string]$Name,
        [Parameter(Mandatory)] [byte[]]$Bytes
    )

    $entry = [System.Formats.Tar.UstarTarEntry]::new(
        [System.Formats.Tar.TarEntryType]::RegularFile,
        $Name)
    $entry.DataStream = [IO.MemoryStream]::new($Bytes, $false)
    try {
        $Writer.WriteEntry($entry)
    } finally {
        $entry.DataStream.Dispose()
    }
}

function Get-TestCaBundleBytes {
    [Text.Encoding]::ASCII.GetBytes(
        "-----BEGIN CERTIFICATE-----`nAA==`n-----END CERTIFICATE-----`n")
}

function New-TestRuntimeLayer {
    param(
        [Parameter(Mandatory)] [byte[]]$BinaryBytes,
        [switch]$OmitCaBundle,
        [switch]$MalformedCaBundle,
        [switch]$InaccessibleBinary,
        [switch]$InaccessibleCaBundle,
        [switch]$TrailingRootOpaque
    )

    $memory = [IO.MemoryStream]::new()
    $writer = [System.Formats.Tar.TarWriter]::new($memory, $true)
    try {
        $entry = [System.Formats.Tar.UstarTarEntry]::new(
            [System.Formats.Tar.TarEntryType]::RegularFile,
            $runtimeBinaryPath)
        $entry.Mode = if ($InaccessibleBinary) {
            [System.IO.UnixFileMode]448
        } else {
            [System.IO.UnixFileMode]493
        }
        $entry.DataStream = [IO.MemoryStream]::new($BinaryBytes, $false)
        try {
            $writer.WriteEntry($entry)
        } finally {
            $entry.DataStream.Dispose()
        }
        if (-not $OmitCaBundle) {
            $caBytes = if ($MalformedCaBundle) {
                [Text.Encoding]::ASCII.GetBytes('not-a-certificate')
            } else {
                Get-TestCaBundleBytes
            }
            $caEntry = [System.Formats.Tar.UstarTarEntry]::new(
                [System.Formats.Tar.TarEntryType]::RegularFile,
                $runtimeCaBundlePath)
            $caEntry.Mode = if ($InaccessibleCaBundle) {
                [System.IO.UnixFileMode]384
            } else {
                [System.IO.UnixFileMode]420
            }
            $caEntry.DataStream = [IO.MemoryStream]::new($caBytes, $false)
            try {
                $writer.WriteEntry($caEntry)
            } finally {
                $caEntry.DataStream.Dispose()
            }
        }
        if ($TrailingRootOpaque) {
            Add-TestTarEntry `
                -Writer $writer `
                -Name '.wh..wh..opq' `
                -Bytes ([byte[]](0))
        }
    } finally {
        $writer.Dispose()
    }
    try {
        $memory.ToArray()
    } finally {
        $memory.Dispose()
    }
}

function New-TestRuntimeArchive {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [byte[]]$ConfigBytes,
        [Parameter(Mandatory)] [byte[]]$LayerBytes,
        [string]$OciConfigSha256,
        [string]$ExtraEntryName
    )

    $configSha256 = [Convert]::ToHexString(
        [Security.Cryptography.SHA256]::HashData($ConfigBytes)).ToLowerInvariant()
    if ([string]::IsNullOrWhiteSpace($OciConfigSha256)) {
        $OciConfigSha256 = $configSha256
    }
    $layerSha256 = [Convert]::ToHexString(
        [Security.Cryptography.SHA256]::HashData($LayerBytes)).ToLowerInvariant()
    $configName = "blobs/sha256/$configSha256"
    $layerName = "blobs/sha256/$layerSha256"
    $manifestBytes = [Text.Encoding]::UTF8.GetBytes((@(
                [ordered]@{
                    Config = $configName
                    RepoTags = @('geoserver-rs:self-test')
                    Layers = @($layerName)
                }) | ConvertTo-Json -Compress))
    $ociManifestBytes = [Text.Encoding]::UTF8.GetBytes((
            [ordered]@{
                schemaVersion = 2
                mediaType = 'application/vnd.oci.image.manifest.v1+json'
                config = [ordered]@{
                    mediaType = 'application/vnd.oci.image.config.v1+json'
                    digest = "sha256:$OciConfigSha256"
                    size = $ConfigBytes.Length
                }
                layers = @([ordered]@{
                        mediaType = 'application/vnd.oci.image.layer.v1.tar'
                        digest = "sha256:$layerSha256"
                        size = $LayerBytes.Length
                    })
            } | ConvertTo-Json -Compress -Depth 8))
    $ociManifestSha256 = [Convert]::ToHexString(
        [Security.Cryptography.SHA256]::HashData($ociManifestBytes)).ToLowerInvariant()
    $ociManifestName = "blobs/sha256/$ociManifestSha256"
    $indexBytes = [Text.Encoding]::UTF8.GetBytes((
            [ordered]@{
                schemaVersion = 2
                mediaType = 'application/vnd.oci.image.index.v1+json'
                manifests = @([ordered]@{
                        mediaType = 'application/vnd.oci.image.manifest.v1+json'
                        digest = "sha256:$ociManifestSha256"
                        size = $ociManifestBytes.Length
                    })
            } | ConvertTo-Json -Compress -Depth 8))
    $layoutBytes = [Text.Encoding]::UTF8.GetBytes('{"imageLayoutVersion":"1.0.0"}')
    $file = [IO.File]::Create($Path)
    $writer = [System.Formats.Tar.TarWriter]::new($file, $false)
    try {
        Add-TestTarEntry -Writer $writer -Name $configName -Bytes $ConfigBytes
        Add-TestTarEntry -Writer $writer -Name $layerName -Bytes $LayerBytes
        Add-TestTarEntry -Writer $writer -Name $ociManifestName -Bytes $ociManifestBytes
        Add-TestTarEntry -Writer $writer -Name 'manifest.json' -Bytes $manifestBytes
        Add-TestTarEntry -Writer $writer -Name 'index.json' -Bytes $indexBytes
        Add-TestTarEntry -Writer $writer -Name 'oci-layout' -Bytes $layoutBytes
        if (-not [string]::IsNullOrWhiteSpace($ExtraEntryName)) {
            Add-TestTarEntry -Writer $writer -Name $ExtraEntryName -Bytes ([byte[]](5))
        }
    } finally {
        $writer.Dispose()
        $file.Dispose()
    }
    $configSha256
}

function Write-TestEvidence {
    param(
        [Parameter(Mandatory)] [string]$Directory,
        [Parameter(Mandatory)] [string]$Archive,
        [Parameter(Mandatory)] [string]$ImageConfigSha256,
        [Parameter(Mandatory)] [string]$BinarySha256
    )

    $document = [ordered]@{
        schema_version = 3
        source_commit = '0123456789abcdef0123456789abcdef01234567'
        image_digest = 'sha256:af306cfa71d987911a781c37b59d7d67d934f49684058f96cf72079c3626bfe0'
        network_mode = 'none'
        network_disabled = $true
        cargo_locked = $true
        cargo_offline = $true
        cargo_all_features = $true
        exit_code = 0
        binary_sha256 = $BinarySha256
        elf_needed = @('libc.so.6')
        build_tool_wrapper_mode = 'common-tool-and-rustc'
        build_tool_invocation_count = [long]42
        build_tool_unique = @('cc', 'ar', 'rustc')
        build_tool_trace_sha256 = ('d' * 64)
        build_explicit_input_count = [long]17
        build_explicit_input_trace_sha256 = ('f' * 64)
        generated_file_count = [long]7
        generated_total_bytes = [long]4096
        generated_tree_sha256 = ('e' * 64)
        runtime_archive_sha256 = (Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash.ToLowerInvariant()
        runtime_ca_bundle_sha256 = [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData((Get-TestCaBundleBytes))).ToLowerInvariant()
        runtime_image_id = "sha256:$ImageConfigSha256"
        runtime_non_root = $true
        runtime_network_disabled = $true
        runtime_read_only = $true
        runtime_health_passed = $true
        runtime_sigterm_exit_code = 0
    }
    $document | ConvertTo-Json | Set-Content `
        -LiteralPath (Join-Path $Directory 'network-isolated-build.json') `
        -Encoding utf8NoBOM
}

if ($SelfTest) {
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) (
        "geoserver-rs-runtime-artifact-$PID-$([guid]::NewGuid().ToString('N'))")
    try {
        $evidence = Join-Path $temporaryRoot 'evidence'
        New-Item -ItemType Directory -Path $evidence | Out-Null
        $archive = Join-Path $temporaryRoot 'runtime.tar'
        $binaryBytes = [byte[]](1, 2, 3, 4, 5, 6, 7, 8)
        $binarySha256 = [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($binaryBytes)).ToLowerInvariant()
        $layerBytes = New-TestRuntimeLayer -BinaryBytes $binaryBytes
        $layerSha256 = [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($layerBytes)).ToLowerInvariant()
        $configBytes = [Text.Encoding]::UTF8.GetBytes((
                [ordered]@{
                    architecture = 'amd64'
                    os = 'linux'
                    config = [ordered]@{
                        User = '10001:10001'
                        Entrypoint = @('/usr/local/bin/geoserver-rs')
                        Cmd = $null
                        WorkingDir = '/'
                        ExposedPorts = [ordered]@{ '8081/tcp' = [ordered]@{} }
                        Env = @('PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin', 'GEOSERVER_RS_LISTEN_ADDRESS=0.0.0.0:8081')
                        Healthcheck = [ordered]@{
                            Test = @('CMD', '/usr/local/bin/geoserver-rs', '--health-check')
                            Interval = 5000000000L
                            Timeout = 3000000000L
                            StartPeriod = 2000000000L
                            Retries = 6
                        }
                    }
                    rootfs = [ordered]@{
                        type = 'layers'
                        diff_ids = @("sha256:$layerSha256")
                    }
                } | ConvertTo-Json -Compress -Depth 16))
        $configSha256 = New-TestRuntimeArchive -Path $archive -ConfigBytes $configBytes -LayerBytes $layerBytes
        Write-TestEvidence -Directory $evidence -Archive $archive -ImageConfigSha256 $configSha256 -BinarySha256 $binarySha256
        # A successful PowerShell verifier does not reset a prior native process exit code.
        # Seed a failure value so the self-test rejects any future dependency on stale
        # LASTEXITCODE state at the verifier boundary.
        $global:LASTEXITCODE = 73
        $result = Test-RuntimeArtifact `
            -Archive $archive `
            -Evidence $evidence `
            -ExpectedCommit '0123456789abcdef0123456789abcdef01234567'
        if ($result.EntryCount -ne 6 -or $result.LayerCount -ne 1) {
            throw 'runtime image artifact self-test cardinality mismatch'
        }

        $absentCommandDocument = [Text.Encoding]::UTF8.GetString($configBytes) |
            ConvertFrom-Json -Depth 16
        [void]$absentCommandDocument.config.PSObject.Properties.Remove('Cmd')
        $absentCommandBytes = [Text.Encoding]::UTF8.GetBytes(
            ($absentCommandDocument | ConvertTo-Json -Compress -Depth 16))
        $absentCommandSha256 = New-TestRuntimeArchive -Path $archive `
            -ConfigBytes $absentCommandBytes -LayerBytes $layerBytes
        Write-TestEvidence -Directory $evidence -Archive $archive `
            -ImageConfigSha256 $absentCommandSha256 -BinarySha256 $binarySha256
        $absentResult = Test-RuntimeArtifact -Archive $archive -Evidence $evidence `
            -ExpectedCommit '0123456789abcdef0123456789abcdef01234567'
        if ($absentResult.EntryCount -ne 6 -or $absentResult.LayerCount -ne 1) {
            throw 'runtime image absent-command self-test cardinality mismatch'
        }
        $configSha256 = New-TestRuntimeArchive -Path $archive `
            -ConfigBytes $configBytes -LayerBytes $layerBytes
        Write-TestEvidence -Directory $evidence -Archive $archive `
            -ImageConfigSha256 $configSha256 -BinarySha256 $binarySha256

        $script:runtimeArchiveMutationOpened = $false
        $script:runtimeEvidenceMutationOpened = $false
        $raceRejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' `
                -BeforeFinalIdentityCheck {
                    try {
                        $mutationStream = [IO.File]::Open(
                            $Archive,
                            [IO.FileMode]::Open,
                            [IO.FileAccess]::Write,
                            [IO.FileShare]::ReadWrite)
                        try {
                            $mutationStream.Position = 0
                            $mutationStream.WriteByte(0)
                            $mutationStream.Flush($true)
                            $script:runtimeArchiveMutationOpened = $true
                        } finally {
                            $mutationStream.Dispose()
                        }
                    } catch [IO.IOException] {
                        # The lifetime read lease is the preferred protection on platforms that enforce it.
                    }
                    try {
                        $evidenceMutationStream = [IO.File]::Open(
                            (Join-Path $Evidence 'network-isolated-build.json'),
                            [IO.FileMode]::Open,
                            [IO.FileAccess]::Write,
                            [IO.FileShare]::ReadWrite)
                        try {
                            $evidenceMutationStream.Position = 0
                            $evidenceMutationStream.WriteByte(0)
                            $evidenceMutationStream.Flush($true)
                            $script:runtimeEvidenceMutationOpened = $true
                        } finally {
                            $evidenceMutationStream.Dispose()
                        }
                    } catch [IO.IOException] {
                        # The evidence lease has the same preferred behavior as the archive lease.
                    }
                } | Out-Null
        } catch {
            $raceRejected = $true
        } finally {
            $mutationOpened = $script:runtimeArchiveMutationOpened
            $evidenceMutationOpened = $script:runtimeEvidenceMutationOpened
            Remove-Variable -Name runtimeArchiveMutationOpened -Scope Script -ErrorAction SilentlyContinue
            Remove-Variable -Name runtimeEvidenceMutationOpened -Scope Script -ErrorAction SilentlyContinue
        }
        if (($mutationOpened -or $evidenceMutationOpened) -and -not $raceRejected) {
            throw 'runtime image artifact self-test accepted input changed during verification'
        }
        if ($raceRejected) {
            $configSha256 = New-TestRuntimeArchive `
                -Path $archive `
                -ConfigBytes $configBytes `
                -LayerBytes $layerBytes
            Write-TestEvidence `
                -Directory $evidence `
                -Archive $archive `
                -ImageConfigSha256 $configSha256 `
                -BinarySha256 $binarySha256
        }

        $opaqueLayerBytes = New-TestRuntimeLayer `
            -BinaryBytes $binaryBytes `
            -TrailingRootOpaque
        $opaqueLayerSha256 = [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($opaqueLayerBytes)).ToLowerInvariant()
        $opaqueConfig = [Text.Encoding]::UTF8.GetString($configBytes) |
            ConvertFrom-Json -Depth 16
        $opaqueConfig.rootfs.diff_ids = @("sha256:$opaqueLayerSha256")
        $opaqueConfigBytes = [Text.Encoding]::UTF8.GetBytes(
            ($opaqueConfig | ConvertTo-Json -Compress -Depth 16))
        $opaqueConfigSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $opaqueConfigBytes `
            -LayerBytes $opaqueLayerBytes
        Write-TestEvidence `
            -Directory $evidence `
            -Archive $archive `
            -ImageConfigSha256 $opaqueConfigSha256 `
            -BinarySha256 $binarySha256
        $opaqueResult = Test-RuntimeArtifact `
            -Archive $archive `
            -Evidence $evidence `
            -ExpectedCommit '0123456789abcdef0123456789abcdef01234567'
        if ($opaqueResult.EntryCount -ne 6 -or $opaqueResult.LayerCount -ne 1) {
            throw 'runtime image artifact self-test rejected order-independent opaque semantics'
        }

        foreach ($filesystemMutation in @(
                'missing-ca', 'malformed-ca', 'inaccessible-binary', 'inaccessible-ca')) {
            $mutatedLayerBytes = switch ($filesystemMutation) {
                'missing-ca' {
                    New-TestRuntimeLayer -BinaryBytes $binaryBytes -OmitCaBundle
                }
                'malformed-ca' {
                    New-TestRuntimeLayer -BinaryBytes $binaryBytes -MalformedCaBundle
                }
                'inaccessible-binary' {
                    New-TestRuntimeLayer -BinaryBytes $binaryBytes -InaccessibleBinary
                }
                'inaccessible-ca' {
                    New-TestRuntimeLayer -BinaryBytes $binaryBytes -InaccessibleCaBundle
                }
            }
            $mutatedLayerSha256 = [Convert]::ToHexString(
                [Security.Cryptography.SHA256]::HashData($mutatedLayerBytes)).ToLowerInvariant()
            $mutatedCaConfig = [Text.Encoding]::UTF8.GetString($configBytes) |
                ConvertFrom-Json -Depth 16
            $mutatedCaConfig.rootfs.diff_ids = @("sha256:$mutatedLayerSha256")
            $mutatedCaConfigBytes = [Text.Encoding]::UTF8.GetBytes(
                ($mutatedCaConfig | ConvertTo-Json -Compress -Depth 16))
            $mutatedCaConfigSha256 = New-TestRuntimeArchive `
                -Path $archive `
                -ConfigBytes $mutatedCaConfigBytes `
                -LayerBytes $mutatedLayerBytes
            Write-TestEvidence `
                -Directory $evidence `
                -Archive $archive `
                -ImageConfigSha256 $mutatedCaConfigSha256 `
                -BinarySha256 $binarySha256
            $rejected = $false
            try {
                Test-RuntimeArtifact `
                    -Archive $archive `
                    -Evidence $evidence `
                    -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
            } catch {
                $rejected = $true
            }
            if (-not $rejected) {
                throw "runtime image artifact self-test accepted a $filesystemMutation mutation"
            }
        }

        $configSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $configBytes `
            -LayerBytes $layerBytes
        Write-TestEvidence `
            -Directory $evidence `
            -Archive $archive `
            -ImageConfigSha256 $configSha256 `
            -BinarySha256 $binarySha256

        $platformConfig = [Text.Encoding]::UTF8.GetString($configBytes) |
            ConvertFrom-Json -Depth 16
        $platformConfig.architecture = 'arm64'
        $platformConfigBytes = [Text.Encoding]::UTF8.GetBytes(
            ($platformConfig | ConvertTo-Json -Compress -Depth 16))
        $platformConfigSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $platformConfigBytes `
            -LayerBytes $layerBytes
        Write-TestEvidence `
            -Directory $evidence `
            -Archive $archive `
            -ImageConfigSha256 $platformConfigSha256 `
            -BinarySha256 $binarySha256
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted platform drift'
        }

        $pathConfig = [Text.Encoding]::UTF8.GetString($configBytes) |
            ConvertFrom-Json -Depth 16
        $pathConfig.config.Env[0] = 'PATH=/tmp'
        $pathConfigBytes = [Text.Encoding]::UTF8.GetBytes(
            ($pathConfig | ConvertTo-Json -Compress -Depth 16))
        $pathConfigSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $pathConfigBytes `
            -LayerBytes $layerBytes
        Write-TestEvidence `
            -Directory $evidence `
            -Archive $archive `
            -ImageConfigSha256 $pathConfigSha256 `
            -BinarySha256 $binarySha256
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted PATH drift'
        }

        $configText = [Text.Encoding]::UTF8.GetString($configBytes)
        $duplicateConfigText = $configText.Replace(
            '"architecture":"amd64"',
            '"architecture":"amd64","architecture":"amd64"')
        if ($duplicateConfigText -eq $configText) {
            throw 'runtime image artifact self-test could not create duplicate JSON keys'
        }
        $duplicateConfigBytes = [Text.Encoding]::UTF8.GetBytes($duplicateConfigText)
        $duplicateConfigSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $duplicateConfigBytes `
            -LayerBytes $layerBytes
        Write-TestEvidence `
            -Directory $evidence `
            -Archive $archive `
            -ImageConfigSha256 $duplicateConfigSha256 `
            -BinarySha256 $binarySha256
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted duplicate JSON keys'
        }

        $typeConfig = [Text.Encoding]::UTF8.GetString($configBytes) |
            ConvertFrom-Json -Depth 16
        $typeConfig.config.Healthcheck.Interval = '5000000000'
        $typeConfigBytes = [Text.Encoding]::UTF8.GetBytes(
            ($typeConfig | ConvertTo-Json -Compress -Depth 16))
        $typeConfigSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $typeConfigBytes `
            -LayerBytes $layerBytes
        Write-TestEvidence `
            -Directory $evidence `
            -Archive $archive `
            -ImageConfigSha256 $typeConfigSha256 `
            -BinarySha256 $binarySha256
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted numeric type drift'
        }

        $configSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $configBytes `
            -LayerBytes $layerBytes
        Write-TestEvidence `
            -Directory $evidence `
            -Archive $archive `
            -ImageConfigSha256 $configSha256 `
            -BinarySha256 $binarySha256

        $summaryPath = Join-Path $evidence 'network-isolated-build.json'
        $summary = Get-Content -LiteralPath $summaryPath -Raw | ConvertFrom-Json
        $summary.binary_sha256 = ('9' * 64)
        $summary | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted server binary identity drift'
        }

        Write-TestEvidence `
            -Directory $evidence `
            -Archive $archive `
            -ImageConfigSha256 $configSha256 `
            -BinarySha256 $binarySha256
        $summary = Get-Content -LiteralPath $summaryPath -Raw | ConvertFrom-Json
        $summary.runtime_ca_bundle_sha256 = ('9' * 64)
        $summary | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted CA bundle identity drift'
        }

        $unsafeConfigDocument = [Text.Encoding]::UTF8.GetString($configBytes) | ConvertFrom-Json -Depth 16
        $unsafeConfigDocument.config.User = '0:0'
        $unsafeConfigBytes = [Text.Encoding]::UTF8.GetBytes(
            ($unsafeConfigDocument | ConvertTo-Json -Compress -Depth 16))
        $unsafeConfigSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $unsafeConfigBytes `
            -LayerBytes $layerBytes
        Write-TestEvidence `
            -Directory $evidence `
            -Archive $archive `
            -ImageConfigSha256 $unsafeConfigSha256 `
            -BinarySha256 $binarySha256
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted execution identity drift'
        }

        $inheritedCommandDocument = [Text.Encoding]::UTF8.GetString($configBytes) |
            ConvertFrom-Json -Depth 16
        $inheritedCommandDocument.config.Cmd = @('bash')
        $inheritedCommandBytes = [Text.Encoding]::UTF8.GetBytes(
            ($inheritedCommandDocument | ConvertTo-Json -Compress -Depth 16))
        $inheritedCommandConfigSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $inheritedCommandBytes `
            -LayerBytes $layerBytes
        Write-TestEvidence `
            -Directory $evidence `
            -Archive $archive `
            -ImageConfigSha256 $inheritedCommandConfigSha256 `
            -BinarySha256 $binarySha256
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted inherited command drift'
        }

        $configSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $configBytes `
            -LayerBytes $layerBytes `
            -OciConfigSha256 ('b' * 64)
        Write-TestEvidence -Directory $evidence -Archive $archive -ImageConfigSha256 $configSha256 -BinarySha256 $binarySha256
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted OCI config identity divergence'
        }

        $configSha256 = New-TestRuntimeArchive -Path $archive -ConfigBytes $configBytes -LayerBytes $layerBytes
        Write-TestEvidence -Directory $evidence -Archive $archive -ImageConfigSha256 $configSha256 -BinarySha256 $binarySha256

        [IO.File]::AppendAllText($archive, 'mutation')
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted archive digest drift'
        }

        Write-TestEvidence `
            -Directory $evidence `
            -Archive $archive `
            -ImageConfigSha256 $configSha256 `
            -BinarySha256 $binarySha256
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted trailing nonzero payload'
        }

        $mutatedConfig = [Text.Encoding]::UTF8.GetBytes((
                [ordered]@{
                    architecture = 'arm64'
                    config = [Text.Encoding]::UTF8.GetString($configBytes) |
                        ConvertFrom-Json -Depth 16 |
                        Select-Object -ExpandProperty config
                    rootfs = [ordered]@{
                        type = 'layers'
                        diff_ids = @("sha256:$layerSha256")
                    }
                } | ConvertTo-Json -Compress -Depth 16))
        [void](New-TestRuntimeArchive -Path $archive -ConfigBytes $mutatedConfig -LayerBytes $layerBytes)
        $summaryPath = Join-Path $evidence 'network-isolated-build.json'
        $summary = Get-Content -LiteralPath $summaryPath -Raw | ConvertFrom-Json
        $summary.runtime_archive_sha256 = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
        $summary | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted image identity drift'
        }

        $configSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $configBytes `
            -LayerBytes ([byte[]](9, 8, 7, 6))
        Write-TestEvidence -Directory $evidence -Archive $archive -ImageConfigSha256 $configSha256 -BinarySha256 $binarySha256
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted layer identity drift'
        }

        $configSha256 = New-TestRuntimeArchive `
            -Path $archive `
            -ConfigBytes $configBytes `
            -LayerBytes $layerBytes `
            -ExtraEntryName '../escape'
        Write-TestEvidence -Directory $evidence -Archive $archive -ImageConfigSha256 $configSha256 -BinarySha256 $binarySha256
        $rejected = $false
        try {
            Test-RuntimeArtifact `
                -Archive $archive `
                -Evidence $evidence `
                -ExpectedCommit '0123456789abcdef0123456789abcdef01234567' | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'runtime image artifact self-test accepted a traversal entry'
        }

        Write-Output 'HOSTED_RUNTIME_ARTIFACT_SELF_TEST=PASS'
    } finally {
        if (Test-Path -LiteralPath $temporaryRoot -PathType Container) {
            Remove-Item -LiteralPath $temporaryRoot -Recurse -Force
        }
    }
    exit 0
}

if ([string]::IsNullOrWhiteSpace($ArchivePath) -or
    [string]::IsNullOrWhiteSpace($EvidenceDirectory) -or
    [string]::IsNullOrWhiteSpace($ExpectedSourceCommit)) {
    throw 'ArchivePath, EvidenceDirectory, and ExpectedSourceCommit are required'
}
$result = Test-RuntimeArtifact `
    -Archive $ArchivePath `
    -Evidence $EvidenceDirectory `
    -ExpectedCommit $ExpectedSourceCommit
Write-Output "HOSTED_RUNTIME_ARTIFACT_ENTRY_COUNT=$($result.EntryCount)"
Write-Output "HOSTED_RUNTIME_ARTIFACT_LAYER_COUNT=$($result.LayerCount)"
Write-Output 'HOSTED_RUNTIME_ARTIFACT_GATE=PASS'
