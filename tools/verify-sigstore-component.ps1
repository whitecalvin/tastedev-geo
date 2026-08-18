param(
    [ValidateSet('license-review', 'ogc-conformance', 'differential-compatibility', 'security',
        'migration-backup-restore', 'oci-runtime', 'rollout', 'hosted-build', 'distributed-runtime')]
    [string]$ComponentId,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceRevision,
    [ValidatePattern('^sha256:[a-f0-9]{64}$')]
    [string]$ExpectedCandidateImageDigest,
    [string]$EvidencePath,
    [string]$SignatureBundlePath,
    [ValidatePattern('^[a-z0-9][a-z0-9._-]{0,63}$')]
    [string]$VerifierId,
    [string]$VerifierBinaryPath,
    [string]$VerificationPolicyPath,
    [string]$TrustRootPath,
    [ValidatePattern('^sha256:[a-f0-9]{64}$')]
    [string]$AcceptanceBindingDigest,
    [ValidatePattern('^sha256:[a-f0-9]{64}$')]
    [string]$ReleasePolicyDigest,
    [ValidatePattern('^sha256:[a-f0-9]{64}$')]
    [string]$ReleaseEvidenceDigest,
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$maximumEvidenceBytes = 1MB
$maximumSignatureBytes = 8MB
$maximumVerifierBytes = 256MB
$maximumPolicyBytes = 8MB

function Get-RegularFileSnapshot {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [long]$MaximumBytes,
        [Parameter(Mandatory)] [string]$Kind
    )
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "$Kind is missing" }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -or
        ($null -ne $item.LinkType -and $item.LinkType -ne 'HardLink') -or
        $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw "$Kind is invalid"
    }
    [pscustomobject]@{
        Path = $item.FullName
        Length = [long]$item.Length
        Digest = 'sha256:' + (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-SnapshotUnchanged {
    param([Parameter(Mandatory)] $Snapshot, [Parameter(Mandatory)] [string]$Kind)
    $current = Get-RegularFileSnapshot -Path $Snapshot.Path -MaximumBytes ([long]::MaxValue) -Kind $Kind
    if ($current.Length -ne $Snapshot.Length -or $current.Digest -cne $Snapshot.Digest) {
        throw "$Kind changed during component verification"
    }
}

function Write-CanonicalJson {
    param([Parameter(Mandatory)] $Value, [Parameter(Mandatory)] [string]$Path)
    $json = ($Value | ConvertTo-Json -Depth 16) -replace "`r", ''
    [IO.File]::WriteAllText($Path, $json + "`n", [Text.UTF8Encoding]::new($false))
}

function Get-Sha256Text {
    param([Parameter(Mandatory)] [string]$Text)
    $bytes = [Text.Encoding]::UTF8.GetBytes($Text)
    try {
        'sha256:' + [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Assert-VerificationPolicy {
    param(
        [Parameter(Mandatory)] $Policy,
        [Parameter(Mandatory)] [string]$Id,
        [Parameter(Mandatory)] [string]$BoundVerifierId,
        [Parameter(Mandatory)] [string]$CertificateIdentity,
        [Parameter(Mandatory)] [string]$CertificateIssuer
    )
    $document = Get-Content -LiteralPath $Policy.Path -Raw | ConvertFrom-Json -Depth 8
    $properties = @($document.PSObject.Properties.Name | Sort-Object)
    $expected = @(@(
            'schema_version', 'component_id', 'verifier_id',
            'certificate_identity_digest', 'certificate_oidc_issuer_digest'
        ) | Sort-Object)
    if (@(Compare-Object $properties $expected -SyncWindow 0).Count -ne 0 -or
        $document.schema_version -ne 1 -or [string]$document.component_id -cne $Id -or
        [string]$document.verifier_id -cne $BoundVerifierId -or
        [string]$document.certificate_identity_digest -cne (Get-Sha256Text $CertificateIdentity) -or
        [string]$document.certificate_oidc_issuer_digest -cne (Get-Sha256Text $CertificateIssuer)) {
        throw 'component verification policy is invalid'
    }
}

function Assert-EvidenceIdentity {
    param(
        [Parameter(Mandatory)] $Evidence,
        [Parameter(Mandatory)] [string]$SourceRevision,
        [Parameter(Mandatory)] [string]$CandidateImageDigest
    )
    $document = Get-Content -LiteralPath $Evidence.Path -Raw | ConvertFrom-Json -Depth 64
    if ($document.schema_version -ne 1 -or [string]$document.decision -cne 'pass' -or
        [string]$document.source_revision -cne $SourceRevision -or
        [string]$document.candidate_image_digest -cne $CandidateImageDigest) {
        throw 'component evidence identity or decision is invalid'
    }
}

function New-ComponentOutputs {
    param(
        [Parameter(Mandatory)] [string]$Id,
        [Parameter(Mandatory)] [string]$SourceRevision,
        [Parameter(Mandatory)] [string]$CandidateImageDigest,
        [Parameter(Mandatory)] $Evidence,
        [Parameter(Mandatory)] $Signature,
        [Parameter(Mandatory)] [string]$BoundVerifierId,
        [Parameter(Mandatory)] $Verifier,
        [Parameter(Mandatory)] $Policy,
        [Parameter(Mandatory)] $TrustRoot,
        [Parameter(Mandatory)] [string]$BindingDigest,
        [Parameter(Mandatory)] [string]$BoundReleasePolicyDigest,
        [Parameter(Mandatory)] [string]$BoundReleaseEvidenceDigest,
        [Parameter(Mandatory)] [string]$Directory
    )
    $output = [IO.Path]::GetFullPath($Directory)
    if (Test-Path -LiteralPath $output) { throw 'component verification output already exists' }
    [IO.Directory]::CreateDirectory($output) | Out-Null
    try {
        $resultPath = Join-Path $output 'signature-verification-result.json'
        $result = [ordered]@{
            schema_version = 1
            component_id = $Id
            verified = $true
            decision = 'pass'
            source_revision = $SourceRevision
            candidate_image_digest = $CandidateImageDigest
            evidence_digest = $Evidence.Digest
            signature_digest = $Signature.Digest
            acceptance_binding_digest = $BindingDigest
            release_policy_digest = $BoundReleasePolicyDigest
            release_evidence_digest = $BoundReleaseEvidenceDigest
            verifier_id = $BoundVerifierId
            verifier_binary_digest = $Verifier.Digest
            verification_policy_digest = $Policy.Digest
            trust_root_digest = $TrustRoot.Digest
        }
        Write-CanonicalJson -Value $result -Path $resultPath
        $resultDigest = 'sha256:' + (Get-FileHash -LiteralPath $resultPath -Algorithm SHA256).Hash.ToLowerInvariant()
        $fragment = [ordered]@{
            id = $Id
            decision = 'pass'
            source_revision = $SourceRevision
            candidate_image_digest = $CandidateImageDigest
            evidence_digest = $Evidence.Digest
            signature_digest = $Signature.Digest
            signature_verification_digest = $resultDigest
            verifier_id = $BoundVerifierId
            verifier_binary_digest = $Verifier.Digest
            verification_policy_digest = $Policy.Digest
            trust_root_digest = $TrustRoot.Digest
        }
        Write-CanonicalJson -Value $fragment -Path (Join-Path $output 'component-fragment.json')
    } catch {
        if ([IO.Directory]::Exists($output)) { [IO.Directory]::Delete($output, $true) }
        throw
    }
}

function Invoke-SelfTest {
    $base = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar)
    $root = Join-Path $base ("tastegeo-component-verification-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
    $pattern = '^' + [regex]::Escape($base + [IO.Path]::DirectorySeparatorChar + "tastegeo-component-verification-$PID-") + '[0-9a-f]{32}$'
    if ($root -notmatch $pattern) { throw 'component verification self-test root is invalid' }
    [IO.Directory]::CreateDirectory($root) | Out-Null
    try {
        $source = '1' * 40
        $image = 'sha256:' + ('2' * 64)
        $paths = @{}
        foreach ($name in @('evidence.json', 'signature.json', 'verifier.bin', 'policy.json', 'trust-root.json')) {
            $paths[$name] = Join-Path $root $name
        }
        [ordered]@{
            schema_version = 1
            decision = 'pass'
            source_revision = $source
            candidate_image_digest = $image
            sample_count = 1
        } | ConvertTo-Json | Set-Content -LiteralPath $paths['evidence.json'] -Encoding utf8NoBOM
        'signature' | Set-Content -LiteralPath $paths['signature.json'] -Encoding utf8NoBOM
        'verifier' | Set-Content -LiteralPath $paths['verifier.bin'] -Encoding utf8NoBOM
        $testIdentity = 'test-component-identity'
        $testIssuer = 'test-component-issuer'
        [ordered]@{
            schema_version = 1
            component_id = 'distributed-runtime'
            verifier_id = 'sigstore-cosign-v3'
            certificate_identity_digest = Get-Sha256Text $testIdentity
            certificate_oidc_issuer_digest = Get-Sha256Text $testIssuer
        } | ConvertTo-Json | Set-Content -LiteralPath $paths['policy.json'] -Encoding utf8NoBOM
        'trust-root' | Set-Content -LiteralPath $paths['trust-root.json'] -Encoding utf8NoBOM
        $evidence = Get-RegularFileSnapshot $paths['evidence.json'] $maximumEvidenceBytes 'evidence'
        $signature = Get-RegularFileSnapshot $paths['signature.json'] $maximumSignatureBytes 'signature'
        $verifier = Get-RegularFileSnapshot $paths['verifier.bin'] $maximumVerifierBytes 'verifier'
        $policy = Get-RegularFileSnapshot $paths['policy.json'] $maximumPolicyBytes 'policy'
        $trust = Get-RegularFileSnapshot $paths['trust-root.json'] $maximumPolicyBytes 'trust root'
        Assert-EvidenceIdentity $evidence $source $image
        Assert-VerificationPolicy $policy 'distributed-runtime' 'sigstore-cosign-v3' $testIdentity $testIssuer
        $policyRejected = $false
        try {
            Assert-VerificationPolicy $policy 'distributed-runtime' 'sigstore-cosign-v3' `
                'different-identity' $testIssuer
        } catch { $policyRejected = $true }
        if (-not $policyRejected) { throw 'component verification self-test accepted policy identity drift' }
        $output = Join-Path $root 'output'
        $digest = 'sha256:' + ('3' * 64)
        New-ComponentOutputs 'distributed-runtime' $source $image $evidence $signature `
            'sigstore-cosign-v3' $verifier $policy $trust $digest $digest $digest $output
        $result = Get-Content -LiteralPath (Join-Path $output 'signature-verification-result.json') -Raw | ConvertFrom-Json
        $fragment = Get-Content -LiteralPath (Join-Path $output 'component-fragment.json') -Raw | ConvertFrom-Json
        if ($result.verified -ne $true -or $result.component_id -cne 'distributed-runtime' -or
            $fragment.evidence_digest -cne $evidence.Digest -or
            $fragment.signature_digest -cne $signature.Digest -or
            $fragment.signature_verification_digest -cne
            ('sha256:' + (Get-FileHash -LiteralPath (Join-Path $output 'signature-verification-result.json') -Algorithm SHA256).Hash.ToLowerInvariant())) {
            throw 'component verification self-test output binding failed'
        }
        Add-Content -LiteralPath $paths['evidence.json'] -Value 'tamper' -Encoding utf8NoBOM
        $rejected = $false
        try { Assert-SnapshotUnchanged $evidence 'evidence' } catch { $rejected = $true }
        if (-not $rejected) { throw 'component verification self-test accepted evidence mutation' }
    } finally {
        if ($root -match $pattern -and [IO.Directory]::Exists($root)) { [IO.Directory]::Delete($root, $true) }
    }
    Write-Output 'COMPONENT_SIGNATURE_RESULT_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }

$requiredText = @{
    ComponentId = $ComponentId; ExpectedSourceRevision = $ExpectedSourceRevision
    ExpectedCandidateImageDigest = $ExpectedCandidateImageDigest; EvidencePath = $EvidencePath
    SignatureBundlePath = $SignatureBundlePath; VerifierId = $VerifierId
    VerifierBinaryPath = $VerifierBinaryPath; VerificationPolicyPath = $VerificationPolicyPath
    TrustRootPath = $TrustRootPath; AcceptanceBindingDigest = $AcceptanceBindingDigest
    ReleasePolicyDigest = $ReleasePolicyDigest; ReleaseEvidenceDigest = $ReleaseEvidenceDigest
    OutputDirectory = $OutputDirectory
}
if (@($requiredText.GetEnumerator() | Where-Object { [string]::IsNullOrWhiteSpace([string]$_.Value) }).Count -ne 0) {
    throw 'component signature verification arguments are incomplete'
}
$identity = [Environment]::GetEnvironmentVariable('TASTEGEO_COMPONENT_CERTIFICATE_IDENTITY', 'Process')
$issuer = [Environment]::GetEnvironmentVariable('TASTEGEO_COMPONENT_OIDC_ISSUER', 'Process')
if ([string]::IsNullOrWhiteSpace($identity)) { throw 'missing environment variable: TASTEGEO_COMPONENT_CERTIFICATE_IDENTITY' }
if ([string]::IsNullOrWhiteSpace($issuer)) { throw 'missing environment variable: TASTEGEO_COMPONENT_OIDC_ISSUER' }

$evidence = Get-RegularFileSnapshot $EvidencePath $maximumEvidenceBytes 'component evidence'
$signature = Get-RegularFileSnapshot $SignatureBundlePath $maximumSignatureBytes 'component signature'
$verifier = Get-RegularFileSnapshot $VerifierBinaryPath $maximumVerifierBytes 'component verifier'
$policy = Get-RegularFileSnapshot $VerificationPolicyPath $maximumPolicyBytes 'verification policy'
$trust = Get-RegularFileSnapshot $TrustRootPath $maximumPolicyBytes 'trust root'
Assert-EvidenceIdentity $evidence $ExpectedSourceRevision $ExpectedCandidateImageDigest
Assert-VerificationPolicy $policy $ComponentId $VerifierId $identity $issuer

& $verifier.Path verify-blob --bundle $signature.Path --trusted-root $trust.Path `
    --certificate-identity $identity --certificate-oidc-issuer $issuer $evidence.Path *> $null
if ($LASTEXITCODE -ne 0) { throw 'component cryptographic signature verification failed' }
Assert-SnapshotUnchanged $evidence 'component evidence'
Assert-SnapshotUnchanged $signature 'component signature'
Assert-SnapshotUnchanged $verifier 'component verifier'
Assert-SnapshotUnchanged $policy 'verification policy'
Assert-SnapshotUnchanged $trust 'trust root'
New-ComponentOutputs $ComponentId $ExpectedSourceRevision $ExpectedCandidateImageDigest `
    $evidence $signature $VerifierId $verifier $policy $trust $AcceptanceBindingDigest `
    $ReleasePolicyDigest $ReleaseEvidenceDigest $OutputDirectory
Write-Output 'COMPONENT_SIGNATURE_RESULT_COUNT=1'
Write-Output 'COMPONENT_SIGNATURE_RESULT_GATE=PASS'
