param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedRunnerSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedCandidateImageDigest,
    [string]$RuntimeArchivePath,
    [string]$HostedBuildEvidenceDirectory,
    [string]$SourcePreparationDirectory,
    [string]$OutputDirectory,
    [string]$EnvFile,
    [ValidateRange(5, 120)] [int]$StartupTimeoutSeconds = 60,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$rust = Split-Path -Parent $PSScriptRoot
$project = Split-Path -Parent $rust
$candidateSetRunner = Join-Path $PSScriptRoot 'run-ogc-cite-candidate-set.ps1'
$runtimeVerifier = Join-Path $PSScriptRoot 'test-hosted-runtime-artifact.ps1'

function Get-RegularSnapshot([string]$Path, [long]$MaximumBytes, [string]$Label) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or
        $item.Length -gt $MaximumBytes) {
        throw "$Label is not a bounded regular file"
    }
    [pscustomobject]@{
        Path = $item.FullName
        Bytes = [long]$item.Length
        Digest = 'sha256:' + (Get-FileHash -LiteralPath $item.FullName `
                -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-SnapshotUnchanged($Snapshot, [long]$MaximumBytes, [string]$Label) {
    $current = Get-RegularSnapshot $Snapshot.Path $MaximumBytes $Label
    if ($current.Bytes -ne $Snapshot.Bytes -or $current.Digest -cne $Snapshot.Digest) {
        throw "$Label changed during the OGC CITE OCI candidate set"
    }
}

function Get-ExplicitEnvironment([string]$Path) {
    $snapshot = Get-RegularSnapshot $Path 1MB 'OGC CITE OCI environment file'
    $values = @{}
    foreach ($line in Get-Content -LiteralPath $snapshot.Path -Encoding UTF8) {
        $match = [regex]::Match($line, '^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$')
        if (-not $match.Success) { continue }
        $name = $match.Groups[1].Value
        if ($values.ContainsKey($name)) { throw "OGC CITE OCI environment variable is duplicated: $name" }
        $value = $match.Groups[2].Value.Trim()
        if ($value.Length -ge 2 -and
            (($value[0] -eq '"' -and $value[-1] -eq '"') -or
             ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
            $value = $value.Substring(1, $value.Length - 2)
        }
        $values[$name] = $value
    }
    foreach ($name in @('REFERENCE_URL', 'GEOSERVER_DATA_DIR', 'POSTGIS_URL')) {
        if (-not $values.ContainsKey($name) -or
            [string]::IsNullOrWhiteSpace([string]$values[$name])) {
            throw "$name is missing"
        }
    }
    [pscustomobject]@{ Snapshot = $snapshot; Values = $values }
}

function Get-ContainerPostgisUri([string]$Value) {
    $uri = $null
    $address = $null
    if (-not [Uri]::TryCreate($Value, [UriKind]::Absolute, [ref]$uri) -or
        [string]$uri.Scheme -notin @('postgres', 'postgresql')) {
        throw 'OGC CITE OCI PostGIS endpoint is invalid'
    }
    $loopback = [string]$uri.Host -ceq 'localhost' -or
        ([Net.IPAddress]::TryParse($uri.Host, [ref]$address) -and
            [Net.IPAddress]::IsLoopback($address))
    if (-not $loopback) {
        throw 'OGC CITE OCI PostGIS endpoint must originate on the local fixture host'
    }
    $builder = [UriBuilder]::new($uri)
    $builder.Host = 'host.docker.internal'
    return $builder.Uri.AbsoluteUri
}

function Get-FreeLoopbackPort {
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $listener.Start()
    try { return ([Net.IPEndPoint]$listener.LocalEndpoint).Port } finally { $listener.Stop() }
}

function Invoke-DockerProcess([string[]]$Arguments) {
    $command = Get-Command docker -ErrorAction Stop
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $command.Source
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($argument in $Arguments) { [void]$start.ArgumentList.Add($argument) }
    $process = [Diagnostics.Process]::new()
    $process.StartInfo = $start
    try {
        if (-not $process.Start()) { throw 'Docker process did not start' }
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $process.WaitForExit()
        [pscustomobject]@{
            ExitCode = [int]$process.ExitCode
            Stdout = $stdout.GetAwaiter().GetResult()
            Stderr = $stderr.GetAwaiter().GetResult()
        }
    } finally { $process.Dispose() }
}

function Get-ArchiveRuntimeImageIdentity(
    [string]$ArchivePath,
    [string]$ExpectedConfigDigest
) {
    $runtimeRoot = [IO.Path]::GetFullPath((Join-Path $rust '.runtime'))
    [IO.Directory]::CreateDirectory($runtimeRoot) | Out-Null
    $temporary = Join-Path $runtimeRoot (
        'ogc-cite-archive-identity-' + [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporary) | Out-Null
    try {
        $tar = (Get-Command tar -ErrorAction Stop).Source
        & $tar -xf $ArchivePath -C $temporary index.json 2>$null
        if ($LASTEXITCODE -ne 0) { throw 'runtime archive OCI index extraction failed' }
        $indexSnapshot = Get-RegularSnapshot (Join-Path $temporary 'index.json') 1MB `
            'runtime archive OCI index'
        $index = Get-Content -LiteralPath $indexSnapshot.Path -Raw -Encoding UTF8 |
            ConvertFrom-Json -Depth 16
        $descriptors = @($index.manifests)
        if ([int]$index.schemaVersion -ne 2 -or $descriptors.Count -ne 1 -or
            [string]$descriptors[0].digest -notmatch '^sha256:[0-9a-f]{64}$' -or
            [string]$descriptors[0].mediaType -notin @(
                'application/vnd.oci.image.manifest.v1+json',
                'application/vnd.docker.distribution.manifest.v2+json'
            )) {
            throw 'runtime archive OCI descriptor is invalid or ambiguous'
        }
        $runtimeDigest = [string]$descriptors[0].digest
        $manifestEntry = 'blobs/sha256/' + $runtimeDigest.Substring(7)
        & $tar -xf $ArchivePath -C $temporary $manifestEntry 2>$null
        if ($LASTEXITCODE -ne 0) { throw 'runtime archive OCI manifest extraction failed' }
        $manifestSnapshot = Get-RegularSnapshot (Join-Path $temporary $manifestEntry) 16MB `
            'runtime archive OCI manifest'
        if ($manifestSnapshot.Digest -cne $runtimeDigest) {
            throw 'runtime archive OCI manifest digest differs from its descriptor'
        }
        $manifest = Get-Content -LiteralPath $manifestSnapshot.Path -Raw -Encoding UTF8 |
            ConvertFrom-Json -Depth 16
        if ([int]$manifest.schemaVersion -ne 2 -or
            [string]$manifest.config.digest -cne $ExpectedConfigDigest -or
            [string]$manifest.config.mediaType -notin @(
                'application/vnd.oci.image.config.v1+json',
                'application/vnd.docker.container.image.v1+json'
            )) {
            throw 'runtime archive OCI manifest does not bind the expected image config'
        }
        [pscustomobject]@{
            ConfigDigest = $ExpectedConfigDigest
            RuntimeDigest = $runtimeDigest
            IndexDigest = $indexSnapshot.Digest
            ManifestBytes = $manifestSnapshot.Bytes
        }
    } finally {
        $resolved = [IO.Path]::GetFullPath($temporary)
        if (-not [IO.Path]::GetDirectoryName($resolved).Equals(
                $runtimeRoot, [StringComparison]::OrdinalIgnoreCase)) {
            throw 'runtime archive identity cleanup target escaped Rust .runtime'
        }
        if (Test-Path -LiteralPath $resolved) {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
}

function Assert-InspectedRuntimeImage($Inspection, [string]$RuntimeDigest) {
    if ($Inspection.ExitCode -ne 0 -or [string]::IsNullOrWhiteSpace($Inspection.Stdout)) {
        throw 'OGC CITE OCI exact runtime image is unavailable'
    }
    $documents = @($Inspection.Stdout | ConvertFrom-Json -Depth 32)
    if ($documents.Count -ne 1 -or [string]$documents[0].Id -cne $RuntimeDigest -or
        $null -eq $documents[0].Descriptor -or
        [string]$documents[0].Descriptor.digest -cne $RuntimeDigest) {
        throw 'OGC CITE OCI loaded image differs from the archive manifest descriptor'
    }
}

function Assert-TrackedSource([string]$Commit) {
    $head = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $head -cne $Commit) {
        throw 'OGC CITE OCI source revision differs'
    }
    & git -C $rust diff --quiet --exit-code HEAD --
    if ($LASTEXITCODE -ne 0) { throw 'OGC CITE OCI source has tracked changes' }
    & git -C $rust diff --cached --quiet --exit-code HEAD --
    if ($LASTEXITCODE -ne 0) { throw 'OGC CITE OCI source has staged changes' }
}

function Invoke-SelfTest {
    $localBuilder = [UriBuilder]::new('postgresql', '127.0.0.1', 5432, 'fixture')
    $localBuilder.UserName = 'selftest'
    $localBuilder.Password = 'nonsecret'
    $localBuilder.Query = 'sslmode=disable'
    $rewritten = Get-ContainerPostgisUri $localBuilder.Uri.AbsoluteUri
    $uri = [Uri]$rewritten
    if ([string]$uri.Host -cne 'host.docker.internal' -or
        [string]$uri.UserInfo -cne 'selftest:nonsecret' -or [int]$uri.Port -ne 5432) {
        throw 'OGC CITE OCI PostGIS rewrite self-test failed'
    }
    $remoteRejected = $false
    try {
        $remoteBuilder = [UriBuilder]::new('postgresql', '192.0.2.1', 5432, 'fixture')
        $remoteBuilder.UserName = 'selftest'
        $remoteBuilder.Password = 'nonsecret'
        Get-ContainerPostgisUri $remoteBuilder.Uri.AbsoluteUri | Out-Null
    } catch { $remoteRejected = $true }
    if (-not $remoteRejected) { throw 'OGC CITE OCI PostGIS rewrite accepted a remote host' }
    $runtimeDigest = 'sha256:' + ('d' * 64)
    $inspectionDocument = [pscustomobject]@{
        Id = $runtimeDigest
        Descriptor = [pscustomobject]@{ digest = $runtimeDigest }
    }
    $inspection = [pscustomobject]@{
        ExitCode = 0
        Stdout = ConvertTo-Json -InputObject @($inspectionDocument) -Depth 8 -Compress
    }
    Assert-InspectedRuntimeImage $inspection $runtimeDigest
    $inspectionDocument.Descriptor.digest = 'sha256:' + ('e' * 64)
    $inspection.Stdout = ConvertTo-Json -InputObject @($inspectionDocument) -Depth 8 -Compress
    $descriptorMismatchRejected = $false
    try { Assert-InspectedRuntimeImage $inspection $runtimeDigest } catch {
        $descriptorMismatchRejected = $true
    }
    if (-not $descriptorMismatchRejected) {
        throw 'OGC CITE OCI image inspection accepted a mismatched manifest descriptor'
    }
    Write-Output 'OGC_CITE_OCI_POSTGIS_REWRITE_SELF_TEST=PASS'
    Write-Output 'OGC_CITE_OCI_RUNTIME_DESCRIPTOR_SELF_TEST=PASS'
    Write-Output 'OGC_CITE_OCI_CANDIDATE_SET_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }

foreach ($value in @(
        $ExpectedSourceCommit, $ExpectedRunnerSourceCommit,
        $ExpectedCandidateImageDigest, $RuntimeArchivePath,
        $HostedBuildEvidenceDirectory, $SourcePreparationDirectory, $OutputDirectory
    )) {
    if ([string]::IsNullOrWhiteSpace($value)) {
        throw 'OGC CITE OCI candidate-set arguments are incomplete'
    }
}
if (-not (Test-Path -LiteralPath $candidateSetRunner -PathType Leaf) -or
    -not (Test-Path -LiteralPath $runtimeVerifier -PathType Leaf)) {
    throw 'OGC CITE OCI repository verifier is missing'
}
if ([string]::IsNullOrWhiteSpace($EnvFile)) { $EnvFile = Join-Path $project '.env' }

Assert-TrackedSource $ExpectedRunnerSourceCommit
$archive = Get-RegularSnapshot $RuntimeArchivePath 1GB 'hosted runtime archive'
$environment = Get-ExplicitEnvironment $EnvFile
$dataDirectory = [IO.Path]::GetFullPath([string]$environment.Values.GEOSERVER_DATA_DIR)
if (-not (Test-Path -LiteralPath $dataDirectory -PathType Container)) {
    throw 'OGC CITE OCI data directory is unavailable'
}
$containerPostgis = Get-ContainerPostgisUri ([string]$environment.Values.POSTGIS_URL)
$evidencePath = Join-Path ([IO.Path]::GetFullPath($HostedBuildEvidenceDirectory)) `
    'network-isolated-build.json'
$evidence = Get-RegularSnapshot $evidencePath 16MB 'hosted network build evidence'
$evidenceDocument = Get-Content -LiteralPath $evidence.Path -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16
if ([string]$evidenceDocument.source_commit -cne $ExpectedSourceCommit -or
    [string]$evidenceDocument.runtime_image_id -cne $ExpectedCandidateImageDigest -or
    ('sha256:' + [string]$evidenceDocument.runtime_archive_sha256) -cne $archive.Digest) {
    throw 'OGC CITE OCI hosted image binding differs'
}

$verifierOutput = (& $runtimeVerifier -ArchivePath $archive.Path `
        -EvidenceDirectory ([IO.Path]::GetFullPath($HostedBuildEvidenceDirectory)) `
        -ExpectedSourceCommit $ExpectedSourceCommit 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $verifierOutput -notmatch '(?m)^HOSTED_RUNTIME_ARTIFACT_GATE=PASS\r?$') {
    throw 'OGC CITE OCI hosted runtime verification failed'
}
$runtimeIdentity = Get-ArchiveRuntimeImageIdentity $archive.Path $ExpectedCandidateImageDigest

$runtimeRoot = [IO.Path]::GetFullPath((Join-Path $rust '.runtime'))
$output = [IO.Path]::GetFullPath($OutputDirectory)
if (-not [IO.Path]::GetDirectoryName($output).Equals(
        $runtimeRoot, [StringComparison]::OrdinalIgnoreCase) -or
    [IO.Path]::GetFileName($output) -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,95}$' -or
    [IO.File]::Exists($output) -or [IO.Directory]::Exists($output)) {
    throw 'OGC CITE OCI output must be a new safe child of Rust .runtime'
}

if (-not $Apply) {
    Assert-SnapshotUnchanged $archive 1GB 'hosted runtime archive'
    Assert-SnapshotUnchanged $evidence 16MB 'hosted network build evidence'
    Assert-SnapshotUnchanged $environment.Snapshot 1MB 'OGC CITE OCI environment file'
    Assert-TrackedSource $ExpectedRunnerSourceCommit
    Write-Output 'OGC_CITE_OCI_CANDIDATE_SET_VALIDATE_ONLY=PASS'
    exit 0
}

$imageInspect = Invoke-DockerProcess @('image', 'inspect', $runtimeIdentity.RuntimeDigest)
if ($imageInspect.ExitCode -ne 0) {
    $load = Invoke-DockerProcess @('image', 'load', '--input', $archive.Path)
    if ($load.ExitCode -ne 0) { throw 'OGC CITE OCI runtime archive load failed' }
    $imageInspect = Invoke-DockerProcess @('image', 'inspect', $runtimeIdentity.RuntimeDigest)
}
Assert-InspectedRuntimeImage $imageInspect $runtimeIdentity.RuntimeDigest

$port = Get-FreeLoopbackPort
$baseUri = "http://127.0.0.1:$port"
$name = 'tastegeo-ogc-cite-oci-' + [guid]::NewGuid().ToString('N')
$containerId = $null
try {
    $arguments = @(
        'run', '-d', '--name', $name,
        '--read-only', '--init',
        '--tmpfs', '/tmp:rw,nosuid,nodev,size=64m',
        '--cap-drop', 'ALL',
        '--security-opt', 'no-new-privileges',
        '--restart', 'no',
        '--add-host', 'host.docker.internal:host-gateway',
        '--publish', "127.0.0.1:$port`:8081",
        '--volume', "${dataDirectory}:/data:ro",
        '--env', 'GEOSERVER_DATA_DIR=/data',
        '--env', 'GEOSERVER_RS_ALLOW_ANONYMOUS_READ=true',
        '--env', "POSTGIS_URL=$containerPostgis",
        '--env', "GEOSERVER_RS_ONLINE_RESOURCE=$baseUri/ows",
        $runtimeIdentity.RuntimeDigest
    )
    $run = Invoke-DockerProcess $arguments
    if ($run.ExitCode -ne 0) { throw 'OGC CITE OCI restricted container start failed' }
    $containerId = $run.Stdout.Trim()
    if ($containerId -notmatch '^[0-9a-f]{64}$') {
        throw 'OGC CITE OCI container identity is invalid'
    }

    $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    $ready = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        try {
            $probe = Invoke-WebRequest -Uri "$baseUri/health/ready" -TimeoutSec 2 `
                -SkipHttpErrorCheck
            if ([int]$probe.StatusCode -eq 200) { $ready = $true; break }
        } catch { }
        Start-Sleep -Milliseconds 250
    }
    if (-not $ready) { throw 'OGC CITE OCI Candidate readiness timeout' }

    & $candidateSetRunner -ExpectedSourceCommit $ExpectedSourceCommit `
        -ExpectedRunnerSourceCommit $ExpectedRunnerSourceCommit `
        -CandidateBaseUri "$baseUri/" -CandidateContainerId $containerId `
        -ExpectedCandidateImageDigest $ExpectedCandidateImageDigest `
        -ExpectedCandidateRuntimeImageDigest $runtimeIdentity.RuntimeDigest `
        -ExpectedRuntimeArchiveDigest $archive.Digest `
        -SourcePreparationDirectory $SourcePreparationDirectory `
        -OutputDirectory $output -EnvFile $EnvFile `
        -StartupTimeoutSeconds $StartupTimeoutSeconds
    if ($LASTEXITCODE -ne 0) { throw 'OGC CITE OCI ordered candidate set failed' }

    $manifest = Get-Content -LiteralPath (Join-Path $output 'candidate-set-manifest.json') `
        -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 32
    if ([int]$manifest.schema_version -ne 2 -or [string]$manifest.status -cne 'pass' -or
        [bool]$manifest.release_eligible -or
        [string]$manifest.source_commit -cne $ExpectedSourceCommit -or
        [string]$manifest.runner_source_commit -cne $ExpectedRunnerSourceCommit -or
        [string]$manifest.candidate_execution_mode -cne 'external-loopback' -or
        [string]$manifest.candidate_image_digest -cne $ExpectedCandidateImageDigest -or
        [string]$manifest.candidate_runtime_image_digest -cne $runtimeIdentity.RuntimeDigest -or
        [string]$manifest.runtime_archive_digest -cne $archive.Digest -or
        [int]$manifest.required_suite_count -ne 7 -or
        [int]$manifest.completed_suite_count -ne 7) {
        throw 'OGC CITE OCI candidate-set manifest is invalid'
    }
    Assert-SnapshotUnchanged $archive 1GB 'hosted runtime archive'
    Assert-SnapshotUnchanged $evidence 16MB 'hosted network build evidence'
    Assert-SnapshotUnchanged $environment.Snapshot 1MB 'OGC CITE OCI environment file'
    Assert-TrackedSource $ExpectedRunnerSourceCommit
    Write-Output 'OGC_CITE_OCI_CANDIDATE_SET_SUITE_COUNT=7'
    Write-Output 'OGC_CITE_OCI_CANDIDATE_SET_GATE=PASS'
} finally {
    if (-not [string]::IsNullOrWhiteSpace($containerId)) {
        & docker container rm --force $containerId *> $null
        if ($LASTEXITCODE -ne 0) {
            Write-Warning 'OGC CITE OCI owned container cleanup failed'
        }
    }
}
