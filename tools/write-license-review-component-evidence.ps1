param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [Parameter(Mandatory)]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [Parameter(Mandatory)]
    [string]$CandidateImageDigest,
    [Parameter(Mandatory)]
    [string]$BuildEvidencePath,
    [Parameter(Mandatory)]
    [string]$OutputDirectory,
    [string]$RustRoot = (Join-Path $PSScriptRoot '..')
)

$ErrorActionPreference = 'Stop'
$rust = [IO.Path]::GetFullPath($RustRoot)
$output = [IO.Path]::GetFullPath($OutputDirectory)
$parent = Split-Path -Parent $output
if (-not (Test-Path -LiteralPath $rust -PathType Container) -or
    -not (Test-Path -LiteralPath $parent -PathType Container) -or
    (Test-Path -LiteralPath $output)) {
    throw 'license-review evidence paths are invalid'
}
$staging = Join-Path $parent ((Split-Path -Leaf $output) + ".staging-$PID")
if (Test-Path -LiteralPath $staging) {
    throw 'license-review evidence staging already exists'
}

function Get-RegularFile {
    param([string]$Path, [long]$MaximumBytes, [string]$Label)
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or
        ($null -ne $item.LinkType -and $item.LinkType -ne 'HardLink') -or
        $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw "$Label is not a bounded regular file"
    }
    $item
}

function Get-Sha256 {
    param([string]$Path)
    'sha256:' + (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Write-CanonicalJson {
    param($Value, [string]$Path)
    $json = ($Value | ConvertTo-Json -Depth 16).Replace("`r`n", "`n") + "`n"
    [IO.File]::WriteAllText($Path, $json, [Text.UTF8Encoding]::new($false))
}

function Assert-UniqueJsonKeys {
    param([System.Text.Json.JsonElement]$Element, [int]$Depth = 0)
    if ($Depth -gt 32) { throw 'build evidence JSON nesting exceeds the limit' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) {
                throw 'build evidence JSON contains a duplicate key'
            }
            Assert-UniqueJsonKeys $property.Value ($Depth + 1)
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        foreach ($item in $Element.EnumerateArray()) {
            Assert-UniqueJsonKeys $item ($Depth + 1)
        }
    }
}

function Read-StrictJson {
    param([string]$Path, [long]$MaximumBytes, [string]$Label)
    $item = Get-RegularFile $Path $MaximumBytes $Label
    $bytes = [IO.File]::ReadAllBytes($item.FullName)
    $stream = [IO.MemoryStream]::new($bytes, $false)
    $document = $null
    try {
        $document = [System.Text.Json.JsonDocument]::Parse($stream)
        Assert-UniqueJsonKeys $document.RootElement
        [Text.Encoding]::UTF8.GetString($bytes) | ConvertFrom-Json -Depth 32
    } catch {
        throw "$Label is not strict JSON"
    } finally {
        if ($null -ne $document) { $document.Dispose() }
        $stream.Dispose()
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

try {
    $head = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedSourceCommit) {
        throw 'the Rust source revision differs from the requested evidence revision'
    }
    if (@(& git -C $rust ls-files -s | Where-Object { $_ -match '^120000\s' }).Count -ne 0) {
        throw 'the corresponding-source tree contains a tracked symlink'
    }

    $buildEvidence = Read-StrictJson $BuildEvidencePath 1MB 'hosted build evidence'
    $buildProperties = @($buildEvidence.PSObject.Properties.Name)
    $requiredBuildProperties = @(
        'schema_version', 'source_commit', 'runtime_image_id', 'network_disabled',
        'cargo_locked', 'cargo_offline', 'runtime_non_root', 'runtime_network_disabled',
        'runtime_read_only', 'runtime_health_passed', 'runtime_sigterm_exit_code'
    )
    if (@($requiredBuildProperties | Where-Object { $_ -notin $buildProperties }).Count -ne 0 -or
        [int]$buildEvidence.schema_version -ne 3 -or
        [string]$buildEvidence.source_commit -cne $ExpectedSourceCommit -or
        [string]$buildEvidence.runtime_image_id -cne $CandidateImageDigest -or
        $buildEvidence.network_disabled -ne $true -or $buildEvidence.cargo_locked -ne $true -or
        $buildEvidence.cargo_offline -ne $true -or $buildEvidence.runtime_non_root -ne $true -or
        $buildEvidence.runtime_network_disabled -ne $true -or
        $buildEvidence.runtime_read_only -ne $true -or
        $buildEvidence.runtime_health_passed -ne $true -or
        [int]$buildEvidence.runtime_sigterm_exit_code -ne 0) {
        throw 'hosted build evidence does not bind the requested source and image'
    }

    $cargoToml = Get-RegularFile (Join-Path $rust 'Cargo.toml') 1MB 'workspace manifest'
    $cargoLock = Get-RegularFile (Join-Path $rust 'Cargo.lock') 16MB 'lock file'
    $license = Get-RegularFile (Join-Path $rust 'LICENSE.md') 1MB 'project license'
    $notice = Get-RegularFile (Join-Path $rust 'NOTICE.md') 1MB 'project notice'
    $readme = Get-RegularFile (Join-Path $rust 'README.md') 2MB 'project readme'
    $manifestText = Get-Content -Raw -LiteralPath $cargoToml.FullName
    $licenseText = Get-Content -Raw -LiteralPath $license.FullName
    $noticeText = Get-Content -Raw -LiteralPath $notice.FullName
    $readmeText = Get-Content -Raw -LiteralPath $readme.FullName
    if ($manifestText -notmatch '(?m)^license\s*=\s*"GPL-3\.0-or-later"\s*$' -or
        $licenseText -notmatch 'GNU GENERAL PUBLIC LICENSE' -or
        $licenseText -notmatch 'Version 3, 29 June 2007' -or
        $noticeText -notmatch [regex]::Escape('Copyright (c) 2026 GXSOFT Co., Ltd.') -or
        $noticeText -notmatch 'GPL-3\.0-or-later' -or
        $readmeText -notmatch 'GPL-3\.0-or-later') {
        throw 'the TasteGeo project license contract is incomplete'
    }

    $denyOutput = & cargo deny --manifest-path $cargoToml.FullName check 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) {
        throw 'the dependency license policy did not pass'
    }
    $metadataText = & cargo metadata --manifest-path $cargoToml.FullName `
        --format-version 1 --locked --offline 2>$null | Out-String
    if ($LASTEXITCODE -ne 0 -or $metadataText.Length -gt 64MB) {
        throw 'bounded dependency metadata is unavailable'
    }
    $metadata = $metadataText | ConvertFrom-Json -Depth 32
    $workspaceIds = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($id in @($metadata.workspace_members)) { [void]$workspaceIds.Add([string]$id) }
    $dependencies = @($metadata.packages | Where-Object {
            -not $workspaceIds.Contains([string]$_.id)
        } | ForEach-Object {
            $declared = [string]$_.license
            $licenseFile = [string]$_.license_file
            if ([string]::IsNullOrWhiteSpace($declared) -and
                [string]::IsNullOrWhiteSpace($licenseFile)) {
                throw 'a dependency lacks declared or file-based license metadata'
            }
            [ordered]@{
                name = [string]$_.name
                version = [string]$_.version
                license = if ([string]::IsNullOrWhiteSpace($declared)) {
                    'detected-by-cargo-deny'
                } else { $declared }
                license_file_present = -not [string]::IsNullOrWhiteSpace($licenseFile)
            }
        } | Sort-Object { $_.name }, { $_.version })
    if ($dependencies.Count -eq 0 -or $dependencies.Count -gt 1024) {
        throw 'dependency license inventory cardinality is invalid'
    }

    [IO.Directory]::CreateDirectory($staging) | Out-Null
    $artifacts = Join-Path $staging 'artifacts'
    [IO.Directory]::CreateDirectory($artifacts) | Out-Null
    $sourceArchive = Join-Path $artifacts 'corresponding-source.zip'
    & git -C $rust archive --format=zip --output=$sourceArchive $ExpectedSourceCommit
    if ($LASTEXITCODE -ne 0) { throw 'corresponding-source archive creation failed' }
    [void](Get-RegularFile $sourceArchive 128MB 'corresponding-source archive')
    $archive = [IO.Compression.ZipFile]::OpenRead($sourceArchive)
    try {
        $archiveEntries = @($archive.Entries | ForEach-Object { $_.FullName })
    } finally {
        $archive.Dispose()
    }
    $requiredArchiveEntries = @(
        'Cargo.toml', 'Cargo.lock', 'LICENSE.md', 'NOTICE.md', 'Dockerfile',
        'Dockerfile.runtime', 'crates/tastegeo-server/Cargo.toml'
    )
    $missingArchiveEntries = @($requiredArchiveEntries | Where-Object {
            $_ -notin $archiveEntries
        })
    $forbiddenArchiveEntries = @($archiveEntries | Where-Object {
            $_ -match '(^|/)(\.env|\.git)(/|$)'
        })
    if ($archiveEntries.Count -eq 0 -or
        $archiveEntries.Count -gt 10000 -or
        $missingArchiveEntries.Count -ne 0 -or $forbiddenArchiveEntries.Count -ne 0) {
        throw 'corresponding-source archive inventory is invalid'
    }

    $projectLicensePath = Join-Path $artifacts 'project-license.json'
    Write-CanonicalJson ([ordered]@{
            schema_version = 1
            check_id = 'project-license'
            decision = 'pass'
            product = 'TasteGeo'
            spdx_expression = 'GPL-3.0-or-later'
            copyright = 'Copyright (c) 2026 GXSOFT Co., Ltd.'
            workspace_manifest_sha256 = Get-Sha256 $cargoToml.FullName
            hosted_build_evidence_sha256 = Get-Sha256 $BuildEvidencePath
            license_sha256 = Get-Sha256 $license.FullName
            notice_sha256 = Get-Sha256 $notice.FullName
            readme_sha256 = Get-Sha256 $readme.FullName
        }) $projectLicensePath
    $dependencyPath = Join-Path $artifacts 'dependency-licenses.json'
    Write-CanonicalJson ([ordered]@{
            schema_version = 1
            check_id = 'dependency-licenses'
            decision = 'pass'
            cargo_deny = 'pass'
            cargo_lock_sha256 = Get-Sha256 $cargoLock.FullName
            dependency_count = $dependencies.Count
            every_dependency_has_license_metadata = $true
        }) $dependencyPath
    $noticesPath = Join-Path $artifacts 'third-party-notices.json'
    Write-CanonicalJson ([ordered]@{
            schema_version = 1
            check_id = 'third-party-notices'
            decision = 'pass'
            notice_sha256 = Get-Sha256 $notice.FullName
            dependency_count = $dependencies.Count
            dependencies = $dependencies
        }) $noticesPath

    $checks = @(
        [ordered]@{ id = 'project-license'; decision = 'pass';
            evidence_digest = Get-Sha256 $projectLicensePath; relative_path = 'project-license.json' },
        [ordered]@{ id = 'dependency-licenses'; decision = 'pass';
            evidence_digest = Get-Sha256 $dependencyPath; relative_path = 'dependency-licenses.json' },
        [ordered]@{ id = 'third-party-notices'; decision = 'pass';
            evidence_digest = Get-Sha256 $noticesPath; relative_path = 'third-party-notices.json' },
        [ordered]@{ id = 'corresponding-source'; decision = 'pass';
            evidence_digest = Get-Sha256 $sourceArchive; relative_path = 'corresponding-source.zip' }
    )
    $inputPath = Join-Path $staging 'license-review-input.json'
    Write-CanonicalJson ([ordered]@{
            schema_version = 1
            component_id = 'license-review'
            source_revision = $ExpectedSourceCommit
            candidate_image_digest = $CandidateImageDigest
            checks = $checks
        }) $inputPath
    $reportPath = Join-Path $staging 'license-review-report.json'
    $gateOutput = & cargo run --quiet --manifest-path $cargoToml.FullName -p tastegeo-compat-tests `
        --bin component-evidence-gate -- --input $inputPath `
        --policy (Join-Path $rust 'docs\release-component-policy.json') `
        --artifact-root $artifacts --output $reportPath 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $reportPath -PathType Leaf)) {
        throw 'license-review component evidence gate failed'
    }
    $report = Get-Content -Raw -LiteralPath $reportPath | ConvertFrom-Json -Depth 16
    if ([string]$report.component_id -cne 'license-review' -or
        [string]$report.decision -cne 'pass' -or [int]$report.check_count -ne 4) {
        throw 'license-review component report is invalid'
    }
    Move-Item -LiteralPath $staging -Destination $output
    Write-Output "LICENSE_REVIEW_DEPENDENCY_COUNT=$($dependencies.Count)"
    Write-Output "LICENSE_REVIEW_SOURCE_ARCHIVE_ENTRY_COUNT=$($archiveEntries.Count)"
    Write-Output 'LICENSE_REVIEW_COMPONENT_EVIDENCE_GATE=PASS'
} catch {
    if (Test-Path -LiteralPath $staging) {
        Remove-Item -LiteralPath $staging -Recurse -Force
    }
    throw
} finally {
    $denyOutput = $null
    $metadataText = $null
}
