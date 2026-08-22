param(
    [string]$EvidenceDirectory,
    [string]$AttestationDirectory,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$requiredKeys = @(
    'schema_version', 'target', 'duration_limit_seconds', 'rss_limit_mb',
    'exit_code', 'coverage_edges', 'executed_units'
)
$requiredTargets = @('geometry_parsers', 'geotiff_open', 'service_parsers')

function Test-HostedFuzzWorkflowPolicy {
    $workflowPath = Join-Path (Split-Path -Parent $PSScriptRoot) '.github\workflows\ci.yml'
    if (-not (Test-Path -LiteralPath $workflowPath -PathType Leaf)) {
        throw 'hosted fuzz workflow is missing'
    }
    $workflow = Get-Content -LiteralPath $workflowPath -Raw
    if ($workflow -notmatch '(?m)^          rustup toolchain install nightly-2026-08-01 --profile minimal\r?$' -or
        $workflow -notmatch '(?m)^          cargo \+nightly-2026-08-01 install --locked cargo-fuzz --version 0\.13\.2\r?$' -or
        $workflow -notmatch '(?m)^        run: cargo \+nightly-2026-08-01 metadata --manifest-path fuzz/Cargo\.toml --locked --no-deps --format-version 1 >/dev/null\r?$' -or
        $workflow -notmatch '(?m)^          git diff --exit-code -- fuzz/Cargo\.lock\r?$') {
        throw 'hosted fuzz toolchain policy drift detected'
    }
}

function Test-EvidenceDirectory([string]$Directory) {
    if (-not (Test-Path -LiteralPath $Directory -PathType Container)) {
        throw 'hosted fuzz evidence directory is missing'
    }
    $files = @(Get-ChildItem -LiteralPath $Directory -Recurse -File)
    $summaries = @($files | Where-Object Extension -eq '.txt')
    if ($summaries.Count -ne 3 -or $files.Count -ne 3) {
        throw 'hosted fuzz evidence must contain exactly three summaries and no crash artifacts'
    }
    $observedTargets = @{}
    foreach ($summary in $summaries) {
        $values = @{}
        foreach ($line in Get-Content -LiteralPath $summary.FullName -Encoding UTF8) {
            if ($line -notmatch '^([a-z_]+)=([A-Za-z0-9_-]+)$') {
                throw 'hosted fuzz summary line is invalid'
            }
            $key = $Matches[1]
            if ($key -notin $requiredKeys -or $values.ContainsKey($key)) {
                throw 'hosted fuzz summary key is invalid or duplicated'
            }
            $values[$key] = $Matches[2]
        }
        if ($values.Count -ne $requiredKeys.Count -or
            @($requiredKeys | Where-Object { -not $values.ContainsKey($_) }).Count -ne 0) {
            throw 'hosted fuzz summary is incomplete'
        }
        if ($values.schema_version -ne '1' -or $values.target -notin $requiredTargets -or
            $observedTargets.ContainsKey($values.target)) {
            throw 'hosted fuzz summary metadata is invalid'
        }
        [uint64]$duration = 0
        [uint64]$rss = 0
        [uint64]$exitCode = 0
        [uint64]$coverage = 0
        [uint64]$units = 0
        if (-not [uint64]::TryParse($values.duration_limit_seconds, [ref]$duration) -or
            -not [uint64]::TryParse($values.rss_limit_mb, [ref]$rss) -or
            -not [uint64]::TryParse($values.exit_code, [ref]$exitCode) -or
            -not [uint64]::TryParse($values.coverage_edges, [ref]$coverage) -or
            -not [uint64]::TryParse($values.executed_units, [ref]$units)) {
            throw 'hosted fuzz summary numeric field is invalid'
        }
        if ($duration -lt 120 -or $duration -gt 3600 -or $rss -lt 128 -or $rss -gt 8192 -or
            $exitCode -ne 0 -or $coverage -eq 0 -or $units -eq 0) {
            throw 'hosted fuzz summary policy failed'
        }
        $observedTargets[$values.target] = $true
    }
    if (@($requiredTargets | Where-Object { -not $observedTargets.ContainsKey($_) }).Count -ne 0) {
        throw 'hosted fuzz target evidence is incomplete'
    }
}

function Test-AttestationDirectory {
    param(
        [Parameter(Mandatory)] [string]$Directory,
        [Parameter(Mandatory)] [string]$EvidenceRoot,
        [Parameter(Mandatory)] [string]$SourceCommit
    )
    if (-not (Test-Path -LiteralPath $Directory -PathType Container)) {
        throw 'hosted fuzz attestation directory is missing'
    }
    $files = @(Get-ChildItem -LiteralPath $Directory -File)
    if ($files.Count -ne 2) { throw 'hosted fuzz attestation shape is invalid' }
    $manifestPath = Join-Path $Directory 'subject-manifest.json'
    $bundlePath = Join-Path $Directory 'subject-manifest.sigstore.json'
    if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf) -or
        -not (Test-Path -LiteralPath $bundlePath -PathType Leaf)) {
        throw 'hosted fuzz attestation files are missing'
    }
    $manifestItem = Get-Item -LiteralPath $manifestPath -Force
    $bundleItem = Get-Item -LiteralPath $bundlePath -Force
    if ($null -ne $manifestItem.LinkType -or $null -ne $bundleItem.LinkType -or
        $manifestItem.Length -le 0 -or $manifestItem.Length -gt 1MB -or
        $bundleItem.Length -le 0 -or $bundleItem.Length -gt 8MB) {
        throw 'hosted fuzz attestation file is invalid'
    }
    $manifest = Get-Content -LiteralPath $manifestItem.FullName -Raw | ConvertFrom-Json -Depth 16
    $actualProperties = @($manifest.PSObject.Properties.Name | Sort-Object)
    $expectedProperties = @(@(
            'repository', 'schema_version', 'source_commit', 'subjects', 'workflow_ref'
        ) | Sort-Object)
    if (@(Compare-Object $actualProperties $expectedProperties -SyncWindow 0).Count -ne 0 -or
        $manifest.schema_version -ne 1 -or $manifest.source_commit -cne $SourceCommit -or
        [string]$manifest.repository -notmatch '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$' -or
        [string]$manifest.workflow_ref -cne "$($manifest.repository)/.github/workflows/ci.yml@refs/heads/main") {
        throw 'hosted fuzz attestation identity is invalid'
    }
    $subjects = @($manifest.subjects)
    if ($subjects.Count -ne 3) { throw 'hosted fuzz attestation subject count is invalid' }
    $evidenceFiles = @(Get-ChildItem -LiteralPath $EvidenceRoot -Filter '*.txt' -File)
    $observed = @{}
    foreach ($subject in $subjects) {
        $subjectProperties = @($subject.PSObject.Properties.Name | Sort-Object)
        if (@(Compare-Object $subjectProperties @('bytes', 'path', 'sha256') -SyncWindow 0).Count -ne 0 -or
            [string]$subject.path -notmatch '(^|/)target/fuzz-evidence/([a-z_]+)\.txt$' -or
            [string]$subject.sha256 -notmatch '^[a-f0-9]{64}$' -or
            [uint64]$subject.bytes -eq 0) {
            throw 'hosted fuzz attestation subject is invalid'
        }
        $name = [IO.Path]::GetFileName([string]$subject.path)
        if ($observed.ContainsKey($name)) { throw 'hosted fuzz attestation subject is duplicated' }
        $evidenceFile = @($evidenceFiles | Where-Object Name -CEQ $name)
        if ($evidenceFile.Count -ne 1 -or [uint64]$evidenceFile[0].Length -ne [uint64]$subject.bytes -or
            (Get-FileHash -LiteralPath $evidenceFile[0].FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne
            [string]$subject.sha256) {
            throw 'hosted fuzz attestation subject binding is invalid'
        }
        $observed[$name] = $true
    }
    $expectedNames = @($requiredTargets | ForEach-Object { "$_.txt" })
    if (@($expectedNames | Where-Object { -not $observed.ContainsKey($_) }).Count -ne 0) {
        throw 'hosted fuzz attestation target binding is incomplete'
    }
    $bundle = Get-Content -LiteralPath $bundleItem.FullName -Raw | ConvertFrom-Json -Depth 64
    if ([string]$bundle.mediaType -cne 'application/vnd.dev.sigstore.bundle.v0.3+json' -or
        $null -eq $bundle.verificationMaterial -or $null -eq $bundle.messageSignature) {
        throw 'hosted fuzz Sigstore bundle shape is invalid'
    }
}

if ($SelfTest) {
    Test-HostedFuzzWorkflowPolicy
    $temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar)
    $temporaryRoot = Join-Path $temporaryBase ("geoserver-rs-fuzz-evidence-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
    $pattern = '^' + [regex]::Escape($temporaryBase + [IO.Path]::DirectorySeparatorChar + "geoserver-rs-fuzz-evidence-$PID-") + '[0-9a-f]{32}$'
    if ([IO.Path]::GetFullPath($temporaryRoot) -notmatch $pattern) { throw 'fuzz evidence self-test root is invalid' }
    [IO.Directory]::CreateDirectory($temporaryRoot) | Out-Null
    try {
        $evidenceRoot = Join-Path $temporaryRoot 'evidence'
        [IO.Directory]::CreateDirectory($evidenceRoot) | Out-Null
        foreach ($target in $requiredTargets) {
            @(
                'schema_version=1', "target=$target", 'duration_limit_seconds=120',
                'rss_limit_mb=2048', 'exit_code=0', 'coverage_edges=1', 'executed_units=1'
            ) | Set-Content -LiteralPath (Join-Path $evidenceRoot "$target.txt") -Encoding utf8NoBOM
        }
        Test-EvidenceDirectory $evidenceRoot
        $attestationRoot = Join-Path $temporaryRoot 'attestations'
        [IO.Directory]::CreateDirectory($attestationRoot) | Out-Null
        $subjects = @($requiredTargets | ForEach-Object {
                $path = Join-Path $evidenceRoot "$_.txt"
                [ordered]@{
                    path = "target/fuzz-evidence/$_.txt"
                    sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
                    bytes = (Get-Item -LiteralPath $path).Length
                }
            })
        [ordered]@{
            schema_version = 1
            source_commit = '0123456789abcdef0123456789abcdef01234567'
            repository = 'example/tastegeo'
            workflow_ref = 'example/tastegeo/.github/workflows/ci.yml@refs/heads/main'
            subjects = $subjects
        } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $attestationRoot 'subject-manifest.json') -Encoding utf8NoBOM
        '{"mediaType":"application/vnd.dev.sigstore.bundle.v0.3+json","verificationMaterial":{},"messageSignature":{}}' | Set-Content -LiteralPath (Join-Path $attestationRoot 'subject-manifest.sigstore.json') -Encoding utf8NoBOM
        Test-AttestationDirectory -Directory $attestationRoot -EvidenceRoot $evidenceRoot `
            -SourceCommit '0123456789abcdef0123456789abcdef01234567'
        $bundlePath = Join-Path $attestationRoot 'subject-manifest.sigstore.json'
        '{"mediaType":"application/vnd.dev.sigstore.bundle+json;version=0.3","verificationMaterial":{},"messageSignature":{}}' | Set-Content -LiteralPath $bundlePath -Encoding utf8NoBOM
        $legacyMediaTypeRejected = $false
        try {
            Test-AttestationDirectory -Directory $attestationRoot -EvidenceRoot $evidenceRoot `
                -SourceCommit '0123456789abcdef0123456789abcdef01234567'
        } catch { $legacyMediaTypeRejected = $true }
        if (-not $legacyMediaTypeRejected) {
            throw 'hosted fuzz evidence self-test accepted a non-canonical Sigstore media type'
        }
        '{"mediaType":"application/vnd.dev.sigstore.bundle.v0.3+json","verificationMaterial":{},"messageSignature":{}}' | Set-Content -LiteralPath $bundlePath -Encoding utf8NoBOM
        $identityRejected = $false
        try {
            Test-AttestationDirectory -Directory $attestationRoot -EvidenceRoot $evidenceRoot `
                -SourceCommit 'ffffffffffffffffffffffffffffffffffffffff'
        } catch { $identityRejected = $true }
        if (-not $identityRejected) { throw 'hosted fuzz evidence self-test accepted a cross-commit splice' }
        Add-Content -LiteralPath (Join-Path $evidenceRoot 'geometry_parsers.txt') -Value 'exit_code=1' -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-EvidenceDirectory $evidenceRoot
            Test-AttestationDirectory -Directory $attestationRoot -EvidenceRoot $evidenceRoot `
                -SourceCommit '0123456789abcdef0123456789abcdef01234567'
        } catch { $rejected = $true }
        if (-not $rejected) { throw 'hosted fuzz evidence self-test accepted tampering' }
    } finally {
        $resolvedRoot = [IO.Path]::GetFullPath($temporaryRoot)
        if ($resolvedRoot -match $pattern -and [IO.Directory]::Exists($resolvedRoot)) {
            [IO.Directory]::Delete($resolvedRoot, $true)
        }
    }
    Write-Output 'HOSTED_FUZZ_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

if ([string]::IsNullOrWhiteSpace($EvidenceDirectory)) { throw 'hosted fuzz evidence directory is required' }
$evidenceRoot = [IO.Path]::GetFullPath($EvidenceDirectory)
Test-EvidenceDirectory $evidenceRoot
if ([string]::IsNullOrWhiteSpace($AttestationDirectory) -xor
    [string]::IsNullOrWhiteSpace($ExpectedSourceCommit)) {
    throw 'hosted fuzz attestation directory and expected source commit are required together'
}
if (-not [string]::IsNullOrWhiteSpace($AttestationDirectory)) {
    Test-AttestationDirectory -Directory ([IO.Path]::GetFullPath($AttestationDirectory)) `
        -EvidenceRoot $evidenceRoot -SourceCommit $ExpectedSourceCommit
    Write-Output 'HOSTED_FUZZ_ATTESTATION_GATE=PASS'
}
Write-Output 'HOSTED_FUZZ_EVIDENCE_TARGET_COUNT=3'
Write-Output 'HOSTED_FUZZ_EVIDENCE_GATE=PASS'
