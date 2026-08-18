param(
    [string]$ComponentEvidencePath,
    [string]$OutputDirectory,
    [ValidatePattern('^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')]
    [string]$Repository,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$maximumEvidenceBytes = 1MB
$maximumBundleBytes = 8MB
$expectedIssuer = 'https://token.actions.githubusercontent.com'
$expectedMediaType = 'application/vnd.dev.sigstore.bundle.v0.3+json'

function Get-WorkspaceRegularFile {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [long]$MaximumBytes,
        [Parameter(Mandatory)] [string]$Kind
    )

    $fullPath = [IO.Path]::GetFullPath($Path)
    $workspace = [IO.Path]::GetFullPath((Get-Location).Path).TrimEnd(
        [IO.Path]::DirectorySeparatorChar,
        [IO.Path]::AltDirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if (-not $fullPath.StartsWith($workspace, [StringComparison]::Ordinal)) {
        throw "$Kind is outside the workspace"
    }
    if (-not (Test-Path -LiteralPath $fullPath -PathType Leaf)) { throw "$Kind is missing" }
    $item = Get-Item -LiteralPath $fullPath -Force
    if ($item.PSIsContainer -or
        ($null -ne $item.LinkType -and $item.LinkType -ne 'HardLink') -or
        $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw "$Kind is invalid"
    }
    [pscustomobject]@{
        Path = $item.FullName
        Length = [long]$item.Length
        Digest = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash
    }
}

function Assert-SnapshotUnchanged {
    param([Parameter(Mandatory)] $Snapshot)
    $current = Get-WorkspaceRegularFile -Path $Snapshot.Path -MaximumBytes $maximumEvidenceBytes -Kind 'component evidence'
    if ($current.Length -ne $Snapshot.Length -or $current.Digest -cne $Snapshot.Digest) {
        throw 'component evidence changed during signing'
    }
}

function Assert-CanonicalBundle {
    param([Parameter(Mandatory)] [string]$Path)
    $bundle = Get-WorkspaceRegularFile -Path $Path -MaximumBytes $maximumBundleBytes -Kind 'component signature bundle'
    $document = Get-Content -LiteralPath $bundle.Path -Raw | ConvertFrom-Json -Depth 64
    if ([string]$document.mediaType -cne $expectedMediaType -or
        $null -eq $document.verificationMaterial -or
        $null -eq $document.messageSignature) {
        throw 'component signature bundle is not a canonical Cosign v3 bundle'
    }
    $bundle
}

function Invoke-SelfTest {
    $root = Join-Path ([IO.Path]::GetFullPath((Get-Location).Path)) `
        ("target/component-signature-selftest-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($root) | Out-Null
    try {
        $evidence = Join-Path $root 'hosted-build-report.json'
        $bundle = Join-Path $root 'hosted-build-report.sigstore.json'
        [IO.File]::WriteAllText($evidence, "{`"decision`":`"pass`"}`n", [Text.UTF8Encoding]::new($false))
        [IO.File]::WriteAllText($bundle, (@{
                    mediaType = $expectedMediaType
                    verificationMaterial = @{}
                    messageSignature = @{}
                } | ConvertTo-Json -Depth 4), [Text.UTF8Encoding]::new($false))
        $snapshot = Get-WorkspaceRegularFile -Path $evidence -MaximumBytes $maximumEvidenceBytes -Kind 'component evidence'
        Assert-CanonicalBundle -Path $bundle | Out-Null
        Assert-SnapshotUnchanged -Snapshot $snapshot
        Write-Output 'HOSTED_BUILD_COMPONENT_SIGNATURE_SELF_TEST=PASS'
    } finally {
        if ([IO.Directory]::Exists($root)) { [IO.Directory]::Delete($root, $true) }
    }
}

if ($SelfTest) {
    Invoke-SelfTest
    exit 0
}
if ([string]::IsNullOrWhiteSpace($ComponentEvidencePath) -or
    [string]::IsNullOrWhiteSpace($OutputDirectory) -or
    [string]::IsNullOrWhiteSpace($Repository)) {
    throw 'ComponentEvidencePath, OutputDirectory, and Repository are required'
}
if ([Environment]::GetEnvironmentVariable('GITHUB_EVENT_NAME', 'Process') -ne 'workflow_dispatch' -or
    [Environment]::GetEnvironmentVariable('GITHUB_REF', 'Process') -ne 'refs/heads/main') {
    throw 'component signing is restricted to manual dispatches on main'
}
$sourceCommit = [Environment]::GetEnvironmentVariable('GITHUB_SHA', 'Process')
$workflowRef = [Environment]::GetEnvironmentVariable('GITHUB_WORKFLOW_REF', 'Process')
$expectedWorkflowRef = "$Repository/.github/workflows/ci.yml@refs/heads/main"
if ($sourceCommit -notmatch '^[0-9a-f]{40}$' -or $workflowRef -cne $expectedWorkflowRef) {
    throw 'component signing source identity is invalid'
}

$evidence = Get-WorkspaceRegularFile -Path $ComponentEvidencePath -MaximumBytes $maximumEvidenceBytes -Kind 'component evidence'
$output = [IO.Path]::GetFullPath($OutputDirectory)
$workspacePrefix = [IO.Path]::GetFullPath((Get-Location).Path).TrimEnd(
    [IO.Path]::DirectorySeparatorChar,
    [IO.Path]::AltDirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
if (-not $output.StartsWith($workspacePrefix, [StringComparison]::Ordinal) -or
    (Test-Path -LiteralPath $output)) {
    throw 'component signature output is invalid'
}
[IO.Directory]::CreateDirectory($output) | Out-Null
$bundlePath = Join-Path $output 'hosted-build-report.sigstore.json'
$certificateIdentity = "https://github.com/$workflowRef"

try {
    & cosign sign-blob --yes --bundle $bundlePath $evidence.Path *> $null
    if ($LASTEXITCODE -ne 0) { throw 'component signature creation failed' }
    Assert-CanonicalBundle -Path $bundlePath | Out-Null
    & cosign verify-blob `
        --bundle $bundlePath `
        --certificate-identity $certificateIdentity `
        --certificate-oidc-issuer $expectedIssuer `
        $evidence.Path *> $null
    if ($LASTEXITCODE -ne 0) { throw 'component signature verification failed' }
    Assert-SnapshotUnchanged -Snapshot $evidence
    Write-Output 'HOSTED_BUILD_COMPONENT_DIRECT_SUBJECT_COUNT=1'
    Write-Output 'HOSTED_BUILD_COMPONENT_SIGNATURE_GATE=PASS'
} catch {
    if ([IO.Directory]::Exists($output)) { [IO.Directory]::Delete($output, $true) }
    throw
}
