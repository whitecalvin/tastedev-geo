$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) `
    ('tastegeo-ssh-component-test-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
try {
    $sshKeygen = (Get-Command ssh-keygen.exe, ssh-keygen -CommandType Application -ErrorAction Stop |
        Select-Object -First 1).Source
    $key = Join-Path $root 'release-key'
    & $sshKeygen -q -t ed25519 -N '' -f $key *> $null
    if ($LASTEXITCODE -ne 0) { throw 'Could not create the temporary SSH signing key.' }
    $fingerprintText = (& $sshKeygen -lf "$key.pub" -E sha256 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or $fingerprintText -notmatch 'SHA256:[A-Za-z0-9+/]+') {
        throw 'Could not determine the temporary SSH public-key fingerprint.'
    }
    $fingerprint = $Matches[0]
    $source = '1' * 40
    $candidate = 'sha256:' + ('2' * 64)
    $binding = 'sha256:' + ('3' * 64)
    $componentPolicy = Join-Path (Split-Path -Parent $PSScriptRoot) `
        'docs\release-component-policy.json'
    $componentPolicyDigest = 'sha256:' + (
        Get-FileHash -LiteralPath $componentPolicy -Algorithm SHA256
    ).Hash.ToLowerInvariant()
    $checks = @(
        'node-independence', 'identity-edge', 'shared-state',
        'failure-partition', 'automatic-rollback'
    )
    $evidenceChecks = for ($index = 0; $index -lt $checks.Count; $index++) {
        [ordered]@{
            id = $checks[$index]
            evidence_digest = 'sha256:' + ([string]($index + 4) * 64)
        }
    }
    $evidence = Join-Path $root 'distributed-runtime-report.json'
    [ordered]@{
        schema_version = 1
        component_id = 'distributed-runtime'
        decision = 'pass'
        source_revision = $source
        candidate_image_digest = $candidate
        policy_revision = 'core-release-components-v1'
        policy_digest = $componentPolicyDigest
        check_count = $checks.Count
        checks = $evidenceChecks
    } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $evidence -Encoding utf8NoBOM
    $principal = 'tastegeo-release-test'
    $policy = Join-Path $root 'verification-policy.json'
    [ordered]@{
        schema_version = 1
        component_id = 'distributed-runtime'
        verifier_id = 'openssh-ssh-keygen-v1'
        signer_principal = $principal
        signer_namespace = 'file'
        public_key_fingerprint = $fingerprint
    } | ConvertTo-Json | Set-Content -LiteralPath $policy -Encoding utf8NoBOM
    $signature = Join-Path $root 'distributed-runtime-report.json.sig'
    & (Join-Path $PSScriptRoot `
        '..\..\tools\cross-platform-release\New-SshDetachedSignature.ps1') `
        -InputPath $evidence -PrivateKeyPath $key -PublicKeyPath "$key.pub" `
        -SignaturePath $signature -ExpectedFingerprint $fingerprint `
        -Principal $principal -Namespace file | Out-Null
    $output = & (Join-Path $PSScriptRoot 'verify-ssh-component-signature.ps1') `
        -ComponentId distributed-runtime -ExpectedSourceRevision $source `
        -ExpectedCandidateImageDigest $candidate -EvidencePath $evidence `
        -SignaturePath $signature -VerifierId openssh-ssh-keygen-v1 `
        -VerificationPolicyPath $policy -PublicKeyPath "$key.pub" `
        -SignerPrincipal $principal -SignerNamespace file `
        -AcceptanceBindingDigest $binding -ReleasePolicyDigest $binding `
        -ReleaseEvidenceDigest $binding -OutputDirectory (Join-Path $root 'output') 2>&1
    if ($LASTEXITCODE -ne 0 -or
        ($output -join "`n") -notmatch 'COMPONENT_SIGNATURE_RESULT_GATE=PASS') {
        throw 'TasteGeo SSH component signature integration test failed.'
    }
}
finally {
    if (Test-Path -LiteralPath $root -PathType Container) {
        Remove-Item -LiteralPath $root -Recurse -Force
    }
}

Write-Output 'SSH_COMPONENT_SIGNATURE_INTEGRATION_GATE=PASS'
