param(
    [ValidateSet('license-review', 'ogc-conformance', 'differential-compatibility', 'security',
        'migration-backup-restore', 'oci-runtime', 'rollout', 'hosted-build', 'distributed-runtime')]
    [string]$ComponentId,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceRevision,
    [ValidatePattern('^sha256:[a-f0-9]{64}$')]
    [string]$ExpectedCandidateImageDigest,
    [ValidatePattern('^sha256:[a-f0-9]{64}$')]
    [string]$ExpectedCandidateBinaryDigest,
    [string]$EvidencePath,
    [string]$SignaturePath,
    [ValidatePattern('^[a-z0-9][a-z0-9._-]{0,63}$')]
    [string]$VerifierId,
    [string]$SshKeygenPath = '',
    [string]$VerificationPolicyPath,
    [string]$PublicKeyPath,
    [string]$SignerPrincipal,
    [string]$SignerNamespace = 'file',
    [ValidatePattern('^sha256:[a-f0-9]{64}$')]
    [string]$AcceptanceBindingDigest,
    [ValidatePattern('^sha256:[a-f0-9]{64}$')]
    [string]$ReleasePolicyDigest,
    [ValidatePattern('^sha256:[a-f0-9]{64}$')]
    [string]$ReleaseEvidenceDigest,
    [string]$OutputDirectory,
    [string]$SelfTestEvidencePath,
    [ValidateSet('license-review', 'ogc-conformance', 'differential-compatibility', 'security',
        'migration-backup-restore', 'oci-runtime', 'rollout', 'hosted-build', 'distributed-runtime')]
    [string]$SelfTestComponentId = 'ogc-conformance',
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$maximumEvidenceBytes = 1MB
$maximumSignatureBytes = 8MB
$maximumVerifierBytes = 256MB
$maximumPolicyBytes = 8MB
$requiredComponentChecks = @{
    'license-review' = @('project-license', 'dependency-licenses', 'third-party-notices', 'corresponding-source')
    'ogc-conformance' = @('ows-common', 'wms', 'wfs', 'wmts', 'wcs')
    'differential-compatibility' = @('same-identity', 'postgis-results', 'cancellation-timeout', 'core-services', 'known-differences')
    'security' = @('attack-matrix', 'hosted-fuzz', 'vulnerability-scan', 'native-ffi-audit', 'distributed-controls')
    'migration-backup-restore' = @('data-dir-migration', 'backup', 'restore', 'rollback', 'rto-rpo')
    'oci-runtime' = @('immutable-image', 'non-root', 'read-only-root', 'network-isolation', 'production-mounts', 'health-termination')
    'rollout' = @('shadow', 'canary', 'automatic-rollback', 'state-integrity')
    'hosted-build' = @('clean-build', 'workspace-tests', 'sbom-provenance', 'reproducibility')
    'distributed-runtime' = @('node-independence', 'identity-edge', 'shared-state', 'failure-partition', 'automatic-rollback')
}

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
        [Parameter(Mandatory)] [string]$Principal,
        [Parameter(Mandatory)] [string]$Namespace,
        [Parameter(Mandatory)] [string]$PublicKeyFingerprint
    )
    $document = Get-Content -LiteralPath $Policy.Path -Raw | ConvertFrom-Json -Depth 8
    $properties = @($document.PSObject.Properties.Name | Sort-Object)
    $expected = @(@(
            'schema_version', 'component_id', 'verifier_id',
            'signer_principal', 'signer_namespace', 'public_key_fingerprint'
        ) | Sort-Object)
    if (@(Compare-Object $properties $expected -SyncWindow 0).Count -ne 0 -or
        $document.schema_version -ne 1 -or [string]$document.component_id -cne $Id -or
        [string]$document.verifier_id -cne $BoundVerifierId -or
        [string]$document.signer_principal -cne $Principal -or
        [string]$document.signer_namespace -cne $Namespace -or
        [string]$document.public_key_fingerprint -cne $PublicKeyFingerprint) {
        throw 'component verification policy is invalid'
    }
}

function Assert-ComponentEvidencePolicy {
    param([Parameter(Mandatory)] $Policy)
    $document = Get-Content -LiteralPath $Policy.Path -Raw | ConvertFrom-Json -Depth 64
    $properties = @($document.PSObject.Properties.Name | Sort-Object)
    $expectedProperties = @('components', 'policy_revision', 'schema_version')
    $components = @($document.components)
    if (@(Compare-Object $properties $expectedProperties -SyncWindow 0).Count -ne 0 -or
        $document.schema_version -ne 1 -or
        [string]$document.policy_revision -cne 'core-release-components-v1' -or
        $components.Count -ne $requiredComponentChecks.Count) {
        throw 'component evidence policy is invalid'
    }
    $observedComponents = @{}
    foreach ($component in $components) {
        $componentProperties = @($component.PSObject.Properties.Name | Sort-Object)
        $id = [string]$component.id
        $checks = @($component.required_checks | ForEach-Object { [string]$_ } | Sort-Object)
        $expectedChecks = @($requiredComponentChecks[$id] | Sort-Object)
        if (@(Compare-Object $componentProperties @('id', 'required_checks') -SyncWindow 0).Count -ne 0 -or
            $null -eq $requiredComponentChecks[$id] -or $observedComponents.ContainsKey($id) -or
            @(Compare-Object $checks $expectedChecks -SyncWindow 0).Count -ne 0) {
            throw 'component evidence policy differs from the fixed release contract'
        }
        $observedComponents[$id] = $true
    }
    if (@(Compare-Object @($observedComponents.Keys | Sort-Object) `
                @($requiredComponentChecks.Keys | Sort-Object) -SyncWindow 0).Count -ne 0) {
        throw 'component evidence policy component set is incomplete'
    }
}

function Assert-EvidenceIdentity {
    param(
        [Parameter(Mandatory)] $Evidence,
        [Parameter(Mandatory)] $ComponentPolicy,
        [Parameter(Mandatory)] [string]$Id,
        [Parameter(Mandatory)] [string]$SourceRevision,
        [Parameter(Mandatory)] [string]$CandidateField,
        [Parameter(Mandatory)] [string]$CandidateDigest
    )
    $document = Get-Content -LiteralPath $Evidence.Path -Raw | ConvertFrom-Json -Depth 64
    $properties = @($document.PSObject.Properties.Name | Sort-Object)
    $expected = @(@(
            'schema_version', 'component_id', 'decision', 'source_revision',
            $CandidateField, 'policy_revision', 'policy_digest', 'check_count', 'checks'
        ) | Sort-Object)
    $checks = @($document.checks)
    if (@(Compare-Object $properties $expected -SyncWindow 0).Count -ne 0 -or
        $document.schema_version -ne 1 -or [string]$document.component_id -cne $Id -or
        [string]$document.decision -cne 'pass' -or
        [string]$document.source_revision -cne $SourceRevision -or
        [string]$document.$CandidateField -cne $CandidateDigest -or
        [string]$document.policy_revision -cne 'core-release-components-v1' -or
        [string]$document.policy_digest -cne $ComponentPolicy.Digest -or
        ($document.check_count -isnot [long] -and $document.check_count -isnot [int]) -or
        $document.check_count -lt 1 -or
        $document.check_count -gt 32 -or $checks.Count -ne $document.check_count) {
        throw 'component evidence identity or decision is invalid'
    }
    $ids = @{}
    $digests = @{}
    foreach ($check in $checks) {
        $checkProperties = @($check.PSObject.Properties.Name | Sort-Object)
        if (@(Compare-Object $checkProperties @('evidence_digest', 'id') -SyncWindow 0).Count -ne 0 -or
            [string]$check.id -notmatch '^[a-z0-9][a-z0-9_-]{0,95}$' -or
            [string]$check.evidence_digest -notmatch '^sha256:[0-9a-f]{64}$' -or
            $ids.ContainsKey([string]$check.id) -or $digests.ContainsKey([string]$check.evidence_digest)) {
            throw 'component evidence check binding is invalid'
        }
        $ids[[string]$check.id] = $true
        $digests[[string]$check.evidence_digest] = $true
    }
    $expectedChecks = @($requiredComponentChecks[$Id] | Sort-Object)
    $observedChecks = @($ids.Keys | Sort-Object)
    if ($null -eq $requiredComponentChecks[$Id] -or
        @(Compare-Object $observedChecks $expectedChecks -SyncWindow 0).Count -ne 0) {
        throw 'component evidence check set differs from the fixed release policy'
    }
}

function New-ComponentOutputs {
    param(
        [Parameter(Mandatory)] [string]$Id,
        [Parameter(Mandatory)] [string]$SourceRevision,
        [Parameter(Mandatory)] [string]$CandidateField,
        [Parameter(Mandatory)] [string]$CandidateDigest,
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
        $result.Insert(5, $CandidateField, $CandidateDigest)
        Write-CanonicalJson -Value $result -Path $resultPath
        $resultDigest = 'sha256:' + (Get-FileHash -LiteralPath $resultPath -Algorithm SHA256).Hash.ToLowerInvariant()
        $fragment = [ordered]@{
            id = $Id
            decision = 'pass'
            source_revision = $SourceRevision
            evidence_digest = $Evidence.Digest
            signature_digest = $Signature.Digest
            signature_verification_digest = $resultDigest
            verifier_id = $BoundVerifierId
            verifier_binary_digest = $Verifier.Digest
            verification_policy_digest = $Policy.Digest
            trust_root_digest = $TrustRoot.Digest
        }
        $fragment.Insert(3, $CandidateField, $CandidateDigest)
        Write-CanonicalJson -Value $fragment -Path (Join-Path $output 'component-fragment.json')
    } catch {
        if ([IO.Directory]::Exists($output)) { [IO.Directory]::Delete($output, $true) }
        throw
    }
}

function Invoke-SelfTest {
    param([string]$ExternalEvidencePath, [string]$ExternalComponentId)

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
        $componentPolicy = Get-RegularFileSnapshot `
            (Join-Path $PSScriptRoot '..\docs\release-component-policy.json') $maximumPolicyBytes `
            'component evidence policy'
        Assert-ComponentEvidencePolicy $componentPolicy
        if (-not [string]::IsNullOrWhiteSpace($ExternalEvidencePath)) {
            $externalEvidence = Get-RegularFileSnapshot `
                $ExternalEvidencePath $maximumEvidenceBytes 'external self-test component evidence'
            Assert-EvidenceIdentity $externalEvidence $componentPolicy $ExternalComponentId `
                ('a' * 40) 'candidate_image_digest' ('sha256:' + ('b' * 64))
            $externalWeakenedPath = Join-Path $root 'weakened-external-evidence.json'
            $externalWeakened = Get-Content -LiteralPath $externalEvidence.Path -Raw |
                ConvertFrom-Json -Depth 64
            $externalWeakened.checks = @($externalWeakened.checks | Select-Object -Skip 1)
            $externalWeakened.check_count = $externalWeakened.checks.Count
            Write-CanonicalJson -Value $externalWeakened -Path $externalWeakenedPath
            $externalWeakenedSnapshot = Get-RegularFileSnapshot `
                $externalWeakenedPath $maximumEvidenceBytes 'weakened external self-test evidence'
            $externalWeakenedRejected = $false
            try {
                Assert-EvidenceIdentity $externalWeakenedSnapshot $componentPolicy `
                    $ExternalComponentId ('a' * 40) 'candidate_image_digest' `
                    ('sha256:' + ('b' * 64))
            } catch { $externalWeakenedRejected = $true }
            if (-not $externalWeakenedRejected) {
                throw 'component verification self-test accepted weakened external evidence'
            }
            Write-Output 'EXTERNAL_COMPONENT_SIGNATURE_INPUT_SELF_TEST=PASS'
        }
        $weakenedPolicyPath = Join-Path $root 'weakened-component-policy.json'
        $weakenedPolicy = Get-Content -LiteralPath $componentPolicy.Path -Raw | ConvertFrom-Json -Depth 64
        $weakenedPolicy.components[0].required_checks = @(
            $weakenedPolicy.components[0].required_checks | Select-Object -Skip 1
        )
        $weakenedPolicy | ConvertTo-Json -Depth 64 | Set-Content `
            -LiteralPath $weakenedPolicyPath -Encoding utf8NoBOM
        $weakenedPolicySnapshot = Get-RegularFileSnapshot `
            $weakenedPolicyPath $maximumPolicyBytes 'weakened component evidence policy'
        $policyDowngradeRejected = $false
        try { Assert-ComponentEvidencePolicy $weakenedPolicySnapshot } catch { $policyDowngradeRejected = $true }
        if (-not $policyDowngradeRejected) {
            throw 'component verification self-test accepted a downgraded component policy'
        }
        [ordered]@{
            schema_version = 1
            component_id = 'distributed-runtime'
            decision = 'pass'
            source_revision = $source
            candidate_image_digest = $image
            policy_revision = 'core-release-components-v1'
            policy_digest = $componentPolicy.Digest
            check_count = 5
            checks = @(
                [ordered]@{ id = 'node-independence'; evidence_digest = 'sha256:' + ('a' * 64) },
                [ordered]@{ id = 'identity-edge'; evidence_digest = 'sha256:' + ('b' * 64) },
                [ordered]@{ id = 'shared-state'; evidence_digest = 'sha256:' + ('c' * 64) },
                [ordered]@{ id = 'failure-partition'; evidence_digest = 'sha256:' + ('d' * 64) },
                [ordered]@{ id = 'automatic-rollback'; evidence_digest = 'sha256:' + ('e' * 64) }
            )
        } | ConvertTo-Json | Set-Content -LiteralPath $paths['evidence.json'] -Encoding utf8NoBOM
        'signature' | Set-Content -LiteralPath $paths['signature.json'] -Encoding utf8NoBOM
        'verifier' | Set-Content -LiteralPath $paths['verifier.bin'] -Encoding utf8NoBOM
        [ordered]@{
            schema_version = 1
            component_id = 'distributed-runtime'
            verifier_id = 'openssh-ssh-keygen-v1'
            signer_principal = 'test-component-signer'
            signer_namespace = 'file'
            public_key_fingerprint = 'SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'
        } | ConvertTo-Json | Set-Content -LiteralPath $paths['policy.json'] -Encoding utf8NoBOM
        'trust-root' | Set-Content -LiteralPath $paths['trust-root.json'] -Encoding utf8NoBOM
        $evidence = Get-RegularFileSnapshot $paths['evidence.json'] $maximumEvidenceBytes 'evidence'
        $signature = Get-RegularFileSnapshot $paths['signature.json'] $maximumSignatureBytes 'signature'
        $verifier = Get-RegularFileSnapshot $paths['verifier.bin'] $maximumVerifierBytes 'verifier'
        $policy = Get-RegularFileSnapshot $paths['policy.json'] $maximumPolicyBytes 'policy'
        $trust = Get-RegularFileSnapshot $paths['trust-root.json'] $maximumPolicyBytes 'trust root'
        Assert-EvidenceIdentity $evidence $componentPolicy 'distributed-runtime' $source `
            'candidate_image_digest' $image
        $nativeEvidencePath = Join-Path $root 'native-evidence.json'
        $nativeEvidenceDocument = Get-Content -LiteralPath $evidence.Path -Raw |
            ConvertFrom-Json -Depth 64
        $nativeEvidenceDocument.PSObject.Properties.Remove('candidate_image_digest')
        $nativeDigest = 'sha256:' + ('9' * 64)
        $nativeEvidenceDocument | Add-Member -NotePropertyName candidate_binary_digest `
            -NotePropertyValue $nativeDigest
        Write-CanonicalJson $nativeEvidenceDocument $nativeEvidencePath
        $nativeEvidence = Get-RegularFileSnapshot $nativeEvidencePath $maximumEvidenceBytes `
            'native evidence'
        Assert-EvidenceIdentity $nativeEvidence $componentPolicy 'distributed-runtime' $source `
            'candidate_binary_digest' $nativeDigest
        $weakenedEvidencePath = Join-Path $root 'weakened-evidence.json'
        $weakened = Get-Content -LiteralPath $paths['evidence.json'] -Raw | ConvertFrom-Json -Depth 64
        $weakened.checks = @($weakened.checks | Select-Object -Skip 1)
        $weakened.check_count = $weakened.checks.Count
        $weakened | ConvertTo-Json -Depth 64 | Set-Content -LiteralPath $weakenedEvidencePath -Encoding utf8NoBOM
        $weakenedSnapshot = Get-RegularFileSnapshot $weakenedEvidencePath $maximumEvidenceBytes 'weakened evidence'
        $weakenedRejected = $false
        try {
            Assert-EvidenceIdentity $weakenedSnapshot $componentPolicy 'distributed-runtime' `
                $source 'candidate_image_digest' $image
        } catch { $weakenedRejected = $true }
        if (-not $weakenedRejected) { throw 'component verification self-test accepted a weakened check set' }
        Assert-VerificationPolicy $policy 'distributed-runtime' 'openssh-ssh-keygen-v1' `
            'test-component-signer' 'file' 'SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'
        $policyRejected = $false
        try {
            Assert-VerificationPolicy $policy 'distributed-runtime' 'openssh-ssh-keygen-v1' `
                'different-principal' 'file' 'SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'
        } catch { $policyRejected = $true }
        if (-not $policyRejected) { throw 'component verification self-test accepted policy identity drift' }
        $output = Join-Path $root 'output'
        $digest = 'sha256:' + ('3' * 64)
        New-ComponentOutputs 'distributed-runtime' $source 'candidate_image_digest' $image `
            $evidence $signature `
            'openssh-ssh-keygen-v1' $verifier $policy $trust $digest $digest $digest $output
        $result = Get-Content -LiteralPath (Join-Path $output 'signature-verification-result.json') -Raw | ConvertFrom-Json
        $fragment = Get-Content -LiteralPath (Join-Path $output 'component-fragment.json') -Raw | ConvertFrom-Json
        if ($result.verified -ne $true -or $result.component_id -cne 'distributed-runtime' -or
            $fragment.evidence_digest -cne $evidence.Digest -or
            $fragment.signature_digest -cne $signature.Digest -or
            $fragment.signature_verification_digest -cne
            ('sha256:' + (Get-FileHash -LiteralPath (Join-Path $output 'signature-verification-result.json') -Algorithm SHA256).Hash.ToLowerInvariant())) {
            throw 'component verification self-test output binding failed'
        }
        $nativeOutput = Join-Path $root 'native-output'
        New-ComponentOutputs 'distributed-runtime' $source 'candidate_binary_digest' `
            $nativeDigest $nativeEvidence $signature 'openssh-ssh-keygen-v1' $verifier $policy `
            $trust $digest $digest $digest $nativeOutput
        $nativeResult = Get-Content -LiteralPath `
            (Join-Path $nativeOutput 'signature-verification-result.json') -Raw |
            ConvertFrom-Json
        if ($null -ne $nativeResult.candidate_image_digest -or
            [string]$nativeResult.candidate_binary_digest -cne $nativeDigest) {
            throw 'component verification self-test native output binding failed'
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

if ($SelfTest) {
    Invoke-SelfTest -ExternalEvidencePath $SelfTestEvidencePath `
        -ExternalComponentId $SelfTestComponentId
    exit 0
}
if (-not [string]::IsNullOrWhiteSpace($SelfTestEvidencePath)) {
    throw 'SelfTestEvidencePath is valid only with SelfTest'
}

$requiredText = @{
    ComponentId = $ComponentId; ExpectedSourceRevision = $ExpectedSourceRevision
    EvidencePath = $EvidencePath
    SignaturePath = $SignaturePath; VerifierId = $VerifierId
    VerificationPolicyPath = $VerificationPolicyPath; PublicKeyPath = $PublicKeyPath
    SignerPrincipal = $SignerPrincipal; SignerNamespace = $SignerNamespace
    AcceptanceBindingDigest = $AcceptanceBindingDigest
    ReleasePolicyDigest = $ReleasePolicyDigest; ReleaseEvidenceDigest = $ReleaseEvidenceDigest
    OutputDirectory = $OutputDirectory
}
if (@($requiredText.GetEnumerator() | Where-Object { [string]::IsNullOrWhiteSpace([string]$_.Value) }).Count -ne 0) {
    throw 'component signature verification arguments are incomplete'
}
$imageBindingPresent = -not [string]::IsNullOrWhiteSpace($ExpectedCandidateImageDigest)
$binaryBindingPresent = -not [string]::IsNullOrWhiteSpace($ExpectedCandidateBinaryDigest)
if ($imageBindingPresent -eq $binaryBindingPresent) {
    throw 'exactly one candidate signature identity is required'
}
$candidateField = if ($imageBindingPresent) {
    'candidate_image_digest'
} else {
    'candidate_binary_digest'
}
$candidateDigest = if ($imageBindingPresent) {
    $ExpectedCandidateImageDigest
} else {
    $ExpectedCandidateBinaryDigest
}
$evidence = Get-RegularFileSnapshot $EvidencePath $maximumEvidenceBytes 'component evidence'
$componentPolicy = Get-RegularFileSnapshot `
    (Join-Path $PSScriptRoot '..\docs\release-component-policy.json') $maximumPolicyBytes `
    'component evidence policy'
$signature = Get-RegularFileSnapshot $SignaturePath $maximumSignatureBytes 'component signature'
if ([string]::IsNullOrWhiteSpace($SshKeygenPath)) {
    $sshCommand = Get-Command ssh-keygen.exe, ssh-keygen -CommandType Application -ErrorAction Stop |
        Select-Object -First 1
    $SshKeygenPath = $sshCommand.Source
}
$verifier = Get-RegularFileSnapshot $SshKeygenPath $maximumVerifierBytes 'OpenSSH verifier'
$policy = Get-RegularFileSnapshot $VerificationPolicyPath $maximumPolicyBytes 'verification policy'
$trust = Get-RegularFileSnapshot $PublicKeyPath $maximumPolicyBytes 'SSH public key'
Assert-ComponentEvidencePolicy $componentPolicy
Assert-EvidenceIdentity $evidence $componentPolicy $ComponentId $ExpectedSourceRevision `
    $candidateField $candidateDigest
$fingerprintText = (& $verifier.Path -lf $trust.Path -E sha256 2>&1 | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $fingerprintText -notmatch 'SHA256:[A-Za-z0-9+/]+') {
    throw 'component SSH public-key fingerprint could not be determined'
}
$fingerprint = $Matches[0]
Assert-VerificationPolicy $policy $ComponentId $VerifierId $SignerPrincipal $SignerNamespace $fingerprint

$allowedSigners = Join-Path ([IO.Path]::GetTempPath()) `
    ('tastegeo-component-allowed-signers-' + [Guid]::NewGuid().ToString('N'))
try {
    "$SignerPrincipal $((Get-Content -LiteralPath $trust.Path -Raw).Trim())" |
        Set-Content -LiteralPath $allowedSigners -Encoding utf8NoBOM
    $startInfo = [Diagnostics.ProcessStartInfo]::new()
    $startInfo.FileName = $verifier.Path
    foreach ($argument in @(
            '-Y', 'verify', '-f', $allowedSigners, '-I', $SignerPrincipal,
            '-n', $SignerNamespace, '-s', $signature.Path
        )) { $startInfo.ArgumentList.Add($argument) }
    $startInfo.UseShellExecute = $false
    $startInfo.RedirectStandardInput = $true
    $startInfo.RedirectStandardOutput = $true
    $startInfo.RedirectStandardError = $true
    $process = [Diagnostics.Process]::Start($startInfo)
    $bytes = [IO.File]::ReadAllBytes($evidence.Path)
    try {
        $process.StandardInput.BaseStream.Write($bytes, 0, $bytes.Length)
        $process.StandardInput.Close()
        $process.WaitForExit()
    }
    finally { [Array]::Clear($bytes, 0, $bytes.Length) }
    if ($process.ExitCode -ne 0) { throw 'component SSH signature verification failed' }
}
finally {
    Remove-Item -LiteralPath $allowedSigners -Force -ErrorAction SilentlyContinue
}
Assert-SnapshotUnchanged $evidence 'component evidence'
Assert-SnapshotUnchanged $componentPolicy 'component evidence policy'
Assert-SnapshotUnchanged $signature 'component signature'
Assert-SnapshotUnchanged $verifier 'component verifier'
Assert-SnapshotUnchanged $policy 'verification policy'
Assert-SnapshotUnchanged $trust 'trust root'
New-ComponentOutputs $ComponentId $ExpectedSourceRevision $candidateField $candidateDigest `
    $evidence $signature $VerifierId $verifier $policy $trust $AcceptanceBindingDigest `
    $ReleasePolicyDigest $ReleaseEvidenceDigest $OutputDirectory
Write-Output 'COMPONENT_SIGNATURE_RESULT_COUNT=1'
Write-Output 'COMPONENT_SIGNATURE_RESULT_GATE=PASS'
