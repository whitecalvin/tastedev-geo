param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')]
    [string]$Repository,
    [string]$BuildEvidencePath,
    [string]$RuntimeArchivePath,
    [string]$SbomRoot,
    [string]$SbomManifestPath,
    [string]$SbomBundlePath,
    [ValidateSet('success')]
    [string]$TestJobResult,
    [ValidateSet('success')]
    [string]$SupplyChainJobResult,
    [ValidateSet('success')]
    [string]$NetworkJobResult,
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$maximumJsonBytes = 1024L * 1024L
$maximumBundleBytes = 8L * 1024L * 1024L
$maximumRuntimeBytes = 1024L * 1024L * 1024L
$requiredChecks = @('clean-build', 'workspace-tests', 'sbom-provenance', 'reproducibility')
$sigstoreVerificationMaximumAttempts = 3
$sigstoreVerificationRetryDelaySeconds = 5

function Invoke-SigstoreVerificationWithRetry {
    param(
        [Parameter(Mandatory)] [scriptblock]$Verifier,
        [scriptblock]$Delay = { param([int]$Seconds) Start-Sleep -Seconds $Seconds },
        [ValidateRange(1, 3)] [int]$MaximumAttempts = $sigstoreVerificationMaximumAttempts,
        [ValidateRange(0, 30)] [int]$RetryDelaySeconds = $sigstoreVerificationRetryDelaySeconds
    )
    for ($attempt = 1; $attempt -le $MaximumAttempts; $attempt++) {
        $exitCode = & $Verifier
        if ([int]$exitCode -eq 0) { return }
        if ($attempt -lt $MaximumAttempts) {
            & $Delay $RetryDelaySeconds
        }
    }
    throw 'SBOM signature verification failed'
}

function Get-RegularFileSnapshot {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [long]$MaximumBytes,
        [Parameter(Mandatory)] [string]$Label
    )
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if (-not $item.PSIsContainer -and $null -eq $item.LinkType -and
        $item.Length -gt 0 -and $item.Length -le $MaximumBytes) {
        return [pscustomobject]@{
            Path = $item.FullName
            Bytes = [long]$item.Length
            Sha256 = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    }
    throw "$Label is not a bounded regular file"
}

function Assert-SnapshotUnchanged {
    param([Parameter(Mandatory)] $Snapshot, [Parameter(Mandatory)] [string]$Label)
    $current = Get-RegularFileSnapshot $Snapshot.Path ([long]$Snapshot.Bytes) $Label
    if ($current.Bytes -ne $Snapshot.Bytes -or $current.Sha256 -cne $Snapshot.Sha256) {
        throw "$Label changed during verification"
    }
}

function Assert-UniqueJsonKeys {
    param([Parameter(Mandatory)] [System.Text.Json.JsonElement]$Element, [int]$Depth = 0)
    if ($Depth -gt 32) { throw 'hosted-build component JSON nesting exceeds the limit' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) {
                throw 'hosted-build component JSON contains a duplicate object key'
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
    param([Parameter(Mandatory)] $Snapshot, [Parameter(Mandatory)] [string]$Label)
    $bytes = [IO.File]::ReadAllBytes($Snapshot.Path)
    $stream = [IO.MemoryStream]::new($bytes, $false)
    $document = $null
    try {
        $document = [System.Text.Json.JsonDocument]::Parse($stream)
        Assert-UniqueJsonKeys $document.RootElement
    } catch {
        throw "$Label is not strict JSON"
    } finally {
        if ($null -ne $document) { $document.Dispose() }
        $stream.Dispose()
    }
    return [Text.Encoding]::UTF8.GetString($bytes) | ConvertFrom-Json -Depth 32
}

function Write-CanonicalJson {
    param([Parameter(Mandatory)] $Value, [Parameter(Mandatory)] [string]$Path)
    $json = ($Value | ConvertTo-Json -Depth 16).Replace("`r`n", "`n") + "`n"
    [IO.File]::WriteAllText($Path, $json, [Text.UTF8Encoding]::new($false))
}

function Write-OutputSet {
    param(
        [Parameter(Mandatory)] [string]$Directory,
        [Parameter(Mandatory)] [string]$SourceCommit,
        [Parameter(Mandatory)] [string]$ImageDigest,
        [Parameter(Mandatory)] [string]$BuildDigest,
        [Parameter(Mandatory)] [string]$RuntimeDigest,
        [Parameter(Mandatory)] [string]$SbomManifestDigest,
        [Parameter(Mandatory)] [string]$SbomBundleDigest,
        [Parameter(Mandatory)] [string]$WorkflowDigest,
        [Parameter(Mandatory)] [int]$SbomCount,
        [Parameter(Mandatory)] $BuildDocument,
        [Parameter(Mandatory)] $ManifestDocument
    )
    if (Test-Path -LiteralPath $Directory) {
        throw 'hosted-build component output directory already exists'
    }
    [IO.Directory]::CreateDirectory($Directory) | Out-Null
    $artifacts = Join-Path $Directory 'artifacts'
    [IO.Directory]::CreateDirectory($artifacts) | Out-Null
    $reports = [ordered]@{
        'clean-build' = [ordered]@{
            schema_version = 1; check_id = 'clean-build'; decision = 'pass'
            source_revision = $SourceCommit; build_evidence_sha256 = $BuildDigest
            test_job = 'success'; supply_chain_job = 'success'; network_job = 'success'
            build_evidence = $BuildDocument
        }
        'workspace-tests' = [ordered]@{
            schema_version = 1; check_id = 'workspace-tests'; decision = 'pass'
            source_revision = $SourceCommit; workflow_sha256 = $WorkflowDigest
            required_steps = @('fmt', 'clippy-all-targets-all-features', 'workspace-all-features', 'doc-tests')
        }
        'sbom-provenance' = [ordered]@{
            schema_version = 1; check_id = 'sbom-provenance'; decision = 'pass'
            source_revision = $SourceCommit; subject_count = $SbomCount
            manifest_sha256 = $SbomManifestDigest; bundle_sha256 = $SbomBundleDigest
            signature_verified = $true
            sbom_manifest = $ManifestDocument
        }
        'reproducibility' = [ordered]@{
            schema_version = 1; check_id = 'reproducibility'; decision = 'pass'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            build_evidence_sha256 = $BuildDigest; runtime_archive_sha256 = $RuntimeDigest
            cargo_locked = $true; cargo_offline = $true; network_disabled = $true
        }
    }
    $checks = @()
    foreach ($id in $requiredChecks) {
        $relative = "$id.json"
        $path = Join-Path $artifacts $relative
        Write-CanonicalJson $reports[$id] $path
        $checks += [ordered]@{
            id = $id; decision = 'pass'
            evidence_digest = 'sha256:' + (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
            relative_path = $relative
        }
    }
    Write-CanonicalJson ([ordered]@{
            schema_version = 1; component_id = 'hosted-build'
            source_revision = $SourceCommit; candidate_image_digest = $ImageDigest
            checks = $checks
        }) (Join-Path $Directory 'hosted-build-input.json')
}

function Assert-HostedBuildDetailBinding {
    param([string]$Directory, $BuildDocument, $ManifestDocument)
    $clean = Get-Content -Raw -LiteralPath (Join-Path $Directory 'artifacts\clean-build.json') |
        ConvertFrom-Json -Depth 32
    $sbom = Get-Content -Raw -LiteralPath (Join-Path $Directory 'artifacts\sbom-provenance.json') |
        ConvertFrom-Json -Depth 32
    if (($clean.build_evidence | ConvertTo-Json -Depth 32 -Compress) -cne
            ($BuildDocument | ConvertTo-Json -Depth 32 -Compress) -or
        ($sbom.sbom_manifest | ConvertTo-Json -Depth 32 -Compress) -cne
            ($ManifestDocument | ConvertTo-Json -Depth 32 -Compress)) {
        throw 'hosted-build component detail binding differs from accepted inputs'
    }
}

function Invoke-HostedBuildComponentGate {
    param([string]$Directory)
    $reportPath = Join-Path $Directory 'hosted-build-report.json'
    $gateOutput = (& cargo run --quiet --manifest-path (Join-Path $PSScriptRoot '..\Cargo.toml') `
            -p compat-tests --bin component-evidence-gate -- `
            --input (Join-Path $Directory 'hosted-build-input.json') `
            --policy (Join-Path $PSScriptRoot '..\docs\release-component-policy.json') `
            --artifact-root (Join-Path $Directory 'artifacts') --output $reportPath 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0) {
        $classification = switch -Regex ($gateOutput) {
            'directory cannot be synced' { 'directory-sync'; break }
            'parent chain' { 'path-chain'; break }
            'after persistence|after directory sync|differs after persistence' { 'persistence'; break }
            '^Error:' { 'gate-error'; break }
            default { 'unknown' }
        }
        if ($gateOutput -match 'os error ([0-9]+)') {
            $classification += "-os-$($Matches[1])"
        }
        throw "hosted-build component gate failed ($classification)"
    }
    if (-not (Test-Path -LiteralPath $reportPath -PathType Leaf)) {
        throw 'hosted-build component gate did not create its report'
    }
    $report = Get-Content -Raw -LiteralPath $reportPath | ConvertFrom-Json -Depth 16
    if ([string]$report.component_id -cne 'hosted-build' -or
        [string]$report.decision -cne 'pass' -or [int]$report.check_count -ne 4) {
        throw 'hosted-build component PASS report is invalid'
    }
}

if ($SelfTest) {
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) ("tastegeo-hosted-build-component-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    try {
        $buildDocument = [pscustomobject]@{
            schema_version = 3; source_commit = 'a' * 40
            runtime_image_id = 'sha256:' + ('b' * 64); cargo_locked = $true
            cargo_offline = $true; network_disabled = $true
        }
        $manifestDocument = [pscustomobject]@{
            schema_version = 1; source_commit = 'a' * 40; repository = 'owner/repository'
            workflow_ref = 'owner/repository/.github/workflows/ci.yml@refs/heads/main'
            subjects = @(1..28 | ForEach-Object {
                    [pscustomobject]@{
                        path = "subject-$_.cdx.json"; bytes = 1; sha256 = ([string]($_ % 10)) * 64
                    }
                })
        }
        Write-OutputSet $temporaryRoot ('a' * 40) ('sha256:' + ('b' * 64)) `
            ('sha256:' + ('c' * 64)) ('sha256:' + ('d' * 64)) `
            ('sha256:' + ('e' * 64)) ('sha256:' + ('f' * 64)) `
            ('sha256:' + ('1' * 64)) 28 $buildDocument $manifestDocument
        Invoke-HostedBuildComponentGate $temporaryRoot
        $input = Get-Content -LiteralPath (Join-Path $temporaryRoot 'hosted-build-input.json') -Raw |
            ConvertFrom-Json -Depth 16
        Assert-HostedBuildDetailBinding $temporaryRoot $buildDocument $manifestDocument
        if (-not (Test-Path -LiteralPath (Join-Path $temporaryRoot 'hosted-build-report.json') `
                -PathType Leaf)) {
            throw 'hosted-build writer self-test did not materialize a component PASS report'
        }
        $verification = (& (Join-Path $PSScriptRoot 'verify-sigstore-component.ps1') -SelfTest `
                -SelfTestComponentId hosted-build `
                -SelfTestEvidencePath (Join-Path $temporaryRoot 'hosted-build-report.json') `
                2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or
            $verification -notmatch 'EXTERNAL_COMPONENT_SIGNATURE_INPUT_SELF_TEST=PASS') {
            throw 'hosted-build component report is incompatible with the signature verifier'
        }
        $ids = @($input.checks | ForEach-Object id)
        if ($input.component_id -cne 'hosted-build' -or
            @(Compare-Object @($ids | Sort-Object) @($requiredChecks | Sort-Object) `
                    -SyncWindow 0).Count -ne 0 -or
            @(Get-ChildItem -LiteralPath (Join-Path $temporaryRoot 'artifacts') -File).Count -ne 4 -or
            @($input.checks | ForEach-Object evidence_digest | Sort-Object -Unique).Count -ne 4) {
            throw 'hosted-build component output self-test is invalid'
        }
        $duplicateRejected = $false
        try {
            Write-OutputSet $temporaryRoot ('a' * 40) ('sha256:' + ('b' * 64)) `
                ('sha256:' + ('c' * 64)) ('sha256:' + ('d' * 64)) `
                ('sha256:' + ('e' * 64)) ('sha256:' + ('f' * 64)) `
                ('sha256:' + ('1' * 64)) 28 $buildDocument $manifestDocument
        } catch { $duplicateRejected = $true }
        if (-not $duplicateRejected) { throw 'hosted-build component output was overwritten' }
        $strictPath = Join-Path ([IO.Path]::GetDirectoryName($temporaryRoot)) `
            ("tastegeo-hosted-build-strict-{0}.json" -f [guid]::NewGuid().ToString('N'))
        [IO.File]::WriteAllText($strictPath, '{"schema_version":1}', [Text.UTF8Encoding]::new($false))
        $strict = Get-RegularFileSnapshot $strictPath $maximumJsonBytes 'strict JSON self-test'
        if ((Read-StrictJson $strict 'strict JSON self-test').schema_version -ne 1) {
            throw 'hosted-build strict JSON self-test did not parse valid input'
        }
        [IO.File]::WriteAllText($strictPath, '{"schema_version":1,"schema_version":2}', [Text.UTF8Encoding]::new($false))
        $duplicateKeyRejected = $false
        try {
            $strict = Get-RegularFileSnapshot $strictPath $maximumJsonBytes 'strict JSON self-test'
            Read-StrictJson $strict 'strict JSON self-test' | Out-Null
        } catch { $duplicateKeyRejected = $true }
        if (-not $duplicateKeyRejected) {
            throw 'hosted-build strict JSON self-test accepted a duplicate key'
        }
        [IO.File]::Delete($strictPath)

        $retryState = [pscustomobject]@{ Attempts = 0; Delays = 0 }
        Invoke-SigstoreVerificationWithRetry -Verifier {
            $retryState.Attempts++
            if ($retryState.Attempts -lt 3) { return 1 }
            return 0
        } -Delay {
            param([int]$Seconds)
            if ($Seconds -ne $sigstoreVerificationRetryDelaySeconds) {
                throw 'Sigstore retry delay differs from the fixed contract'
            }
            $retryState.Delays++
        }
        if ($retryState.Attempts -ne 3 -or $retryState.Delays -ne 2) {
            throw 'Sigstore transient-failure retry count is invalid'
        }

        $failureState = [pscustomobject]@{ Attempts = 0; Delays = 0 }
        $persistentFailureRejected = $false
        try {
            Invoke-SigstoreVerificationWithRetry -Verifier {
                $failureState.Attempts++
                return 1
            } -Delay {
                param([int]$Seconds)
                if ($Seconds -ne $sigstoreVerificationRetryDelaySeconds) {
                    throw 'Sigstore retry delay differs from the fixed contract'
                }
                $failureState.Delays++
            }
        } catch {
            if ($_.Exception.Message -eq 'SBOM signature verification failed') {
                $persistentFailureRejected = $true
            } else {
                throw
            }
        }
        if (-not $persistentFailureRejected -or
            $failureState.Attempts -ne 3 -or $failureState.Delays -ne 2) {
            throw 'Sigstore persistent-failure retry boundary is invalid'
        }
        Write-Output 'HOSTED_BUILD_SIGSTORE_RETRY_SELF_TEST=PASS'
    } finally {
        if ($null -ne $strictPath -and (Test-Path -LiteralPath $strictPath)) {
            [IO.File]::Delete($strictPath)
        }
        if (Test-Path -LiteralPath $temporaryRoot) {
            [IO.Directory]::Delete($temporaryRoot, $true)
        }
    }
    Write-Output 'HOSTED_BUILD_COMPONENT_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

$requiredValues = @(
    $ExpectedSourceCommit, $Repository, $BuildEvidencePath, $RuntimeArchivePath, $SbomRoot,
    $SbomManifestPath, $SbomBundlePath, $TestJobResult, $SupplyChainJobResult,
    $NetworkJobResult, $OutputDirectory
)
if (@($requiredValues | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'hosted-build component evidence arguments are incomplete'
}
if ([Environment]::GetEnvironmentVariable('GITHUB_EVENT_NAME', 'Process') -cne 'workflow_dispatch' -or
    [Environment]::GetEnvironmentVariable('GITHUB_REF', 'Process') -cne 'refs/heads/main' -or
    [Environment]::GetEnvironmentVariable('GITHUB_SHA', 'Process') -cne $ExpectedSourceCommit -or
    [Environment]::GetEnvironmentVariable('GITHUB_REPOSITORY', 'Process') -cne $Repository -or
    [Environment]::GetEnvironmentVariable('GITHUB_WORKFLOW_REF', 'Process') -cne
        "$Repository/.github/workflows/ci.yml@refs/heads/main") {
    throw 'hosted-build component workflow identity is invalid'
}

$build = Get-RegularFileSnapshot $BuildEvidencePath $maximumJsonBytes 'network build evidence'
$runtime = Get-RegularFileSnapshot $RuntimeArchivePath $maximumRuntimeBytes 'runtime archive'
$manifest = Get-RegularFileSnapshot $SbomManifestPath $maximumJsonBytes 'SBOM manifest'
$bundle = Get-RegularFileSnapshot $SbomBundlePath $maximumBundleBytes 'SBOM signature bundle'
$workflow = Get-RegularFileSnapshot (Join-Path (Split-Path -Parent $PSScriptRoot) '.github\workflows\ci.yml') `
    $maximumJsonBytes 'workflow policy'

$networkOutput = (& (Join-Path $PSScriptRoot 'test-hosted-network-build-evidence.ps1') `
        -EvidenceDirectory (Split-Path -Parent $build.Path) `
        -ExpectedSourceCommit $ExpectedSourceCommit 2>&1 | Out-String)
if ($networkOutput -notmatch 'HOSTED_NETWORK_BUILD_EVIDENCE_GATE=PASS') {
    throw 'network build evidence verification failed'
}
$runtimeOutput = (& (Join-Path $PSScriptRoot 'test-hosted-runtime-artifact.ps1') `
        -ArchivePath $runtime.Path -EvidenceDirectory (Split-Path -Parent $build.Path) `
        -ExpectedSourceCommit $ExpectedSourceCommit 2>&1 | Out-String)
if ($runtimeOutput -notmatch 'HOSTED_RUNTIME_ARTIFACT_GATE=PASS') {
    throw 'runtime artifact verification failed'
}

$buildDocument = Read-StrictJson $build 'network build evidence'
if ($buildDocument.source_commit -cne $ExpectedSourceCommit -or
    [string]$buildDocument.runtime_image_id -notmatch '^sha256:[a-f0-9]{64}$' -or
    [string]$buildDocument.runtime_archive_sha256 -cne $runtime.Sha256 -or
    $buildDocument.cargo_locked -ne $true -or $buildDocument.cargo_offline -ne $true -or
    $buildDocument.network_disabled -ne $true) {
    throw 'network build evidence binding is invalid'
}

$manifestDocument = Read-StrictJson $manifest 'SBOM manifest'
$subjects = @($manifestDocument.subjects)
if ($manifestDocument.schema_version -ne 1 -or
    $manifestDocument.source_commit -cne $ExpectedSourceCommit -or
    $manifestDocument.repository -cne $Repository -or
    $manifestDocument.workflow_ref -cne "$Repository/.github/workflows/ci.yml@refs/heads/main" -or
    $subjects.Count -ne 28) {
    throw 'SBOM manifest identity is invalid'
}
$sbomRootPath = (Resolve-Path -LiteralPath $SbomRoot).Path
$sbomFiles = @(Get-ChildItem -LiteralPath $sbomRootPath -Recurse -Filter '*.cdx.json' -File)
if ($sbomFiles.Count -ne 28) { throw 'SBOM artifact cardinality is invalid' }
$seenSubjects = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($subject in $subjects) {
    $relative = ([string]$subject.path).Replace('/', [IO.Path]::DirectorySeparatorChar)
    if ([string]$subject.path -notmatch '^(?:crates/[^/]+/)?[A-Za-z0-9_.-]+\.cdx\.json$' -or
        -not $seenSubjects.Add([string]$subject.path) -or
        [string]$subject.sha256 -notmatch '^[a-f0-9]{64}$' -or [uint64]$subject.bytes -eq 0) {
        throw 'SBOM manifest subject is invalid'
    }
    $candidate = [IO.Path]::GetFullPath((Join-Path $sbomRootPath $relative))
    if (-not $candidate.StartsWith($sbomRootPath + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'SBOM manifest subject escapes its root'
    }
    $snapshot = Get-RegularFileSnapshot $candidate $maximumJsonBytes 'CycloneDX SBOM'
    if ($snapshot.Bytes -ne [uint64]$subject.bytes -or $snapshot.Sha256 -cne [string]$subject.sha256) {
        throw 'SBOM manifest subject binding is invalid'
    }
}

$cosign = Get-Command cosign -ErrorAction Stop
$identity = "https://github.com/$($manifestDocument.workflow_ref)"
Invoke-SigstoreVerificationWithRetry -Verifier {
    & $cosign.Source verify-blob --bundle $bundle.Path --certificate-identity $identity `
        --certificate-oidc-issuer 'https://token.actions.githubusercontent.com' $manifest.Path *> $null
    return $LASTEXITCODE
}

Assert-SnapshotUnchanged $build 'network build evidence'
Assert-SnapshotUnchanged $runtime 'runtime archive'
Assert-SnapshotUnchanged $manifest 'SBOM manifest'
Assert-SnapshotUnchanged $bundle 'SBOM signature bundle'
Assert-SnapshotUnchanged $workflow 'workflow policy'

Write-OutputSet $OutputDirectory $ExpectedSourceCommit ([string]$buildDocument.runtime_image_id) `
    ('sha256:' + $build.Sha256) ('sha256:' + $runtime.Sha256) `
    ('sha256:' + $manifest.Sha256) ('sha256:' + $bundle.Sha256) `
    ('sha256:' + $workflow.Sha256) $subjects.Count $buildDocument $manifestDocument
Assert-HostedBuildDetailBinding $OutputDirectory $buildDocument $manifestDocument
Write-Output 'HOSTED_BUILD_COMPONENT_CHECK_COUNT=4'
Write-Output 'HOSTED_BUILD_COMPONENT_EVIDENCE_GATE=PASS'
