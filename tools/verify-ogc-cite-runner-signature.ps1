param(
    [string]$StatementPath,
    [string]$SignatureBundlePath,
    [string]$VerifierBinaryPath,
    [string]$VerificationPolicyPath,
    [string]$TrustRootPath,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedCandidateImageDigest,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedRunnerIdentityDigest,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'

function Get-Snapshot {
    param([string]$Path, [long]$MaximumBytes, [string]$Label)
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or
        $item.Length -gt $MaximumBytes) { throw "$Label is not a bounded regular file" }
    [pscustomobject]@{
        Path = $item.FullName
        Bytes = [long]$item.Length
        Digest = 'sha256:' + (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-Unchanged {
    param($Snapshot, [long]$MaximumBytes, [string]$Label)
    $current = Get-Snapshot $Snapshot.Path $MaximumBytes $Label
    if ($current.Bytes -ne $Snapshot.Bytes -or $current.Digest -cne $Snapshot.Digest) {
        throw "$Label changed during cryptographic verification"
    }
}

function Get-Sha256Text([string]$Text) {
    $bytes = [Text.Encoding]::UTF8.GetBytes($Text)
    try {
        'sha256:' + [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    } finally { [Array]::Clear($bytes, 0, $bytes.Length) }
}

function Assert-UniqueJsonKeys {
    param([System.Text.Json.JsonElement]$Element, [int]$Depth = 0)
    if ($Depth -gt 16) { throw 'OGC runner signature JSON depth exceeds policy' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) { throw 'OGC runner signature JSON contains a duplicate key' }
            Assert-UniqueJsonKeys $property.Value ($Depth + 1)
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        foreach ($item in $Element.EnumerateArray()) { Assert-UniqueJsonKeys $item ($Depth + 1) }
    }
}

function Read-StrictJson($Snapshot, [string]$Label) {
    $bytes = [IO.File]::ReadAllBytes($Snapshot.Path)
    $memory = [IO.MemoryStream]::new($bytes, $false)
    $document = $null
    try {
        if ($bytes.Length -ne $Snapshot.Bytes -or
            ('sha256:' + [Convert]::ToHexString(
                [Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()) -cne
                $Snapshot.Digest) { throw "$Label changed before parsing" }
        $options = [System.Text.Json.JsonDocumentOptions]::new()
        $options.MaxDepth = 16
        $document = [System.Text.Json.JsonDocument]::Parse($memory, $options)
        Assert-UniqueJsonKeys $document.RootElement
        $text = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
        return $text | ConvertFrom-Json -Depth 16
    } catch { throw "$Label is not strict JSON" } finally {
        if ($null -ne $document) { $document.Dispose() }
        $memory.Dispose()
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Assert-ExactProperties($Value, [string[]]$Expected, [string]$Label) {
    $actual = @($Value.PSObject.Properties.Name | Sort-Object)
    $wanted = @($Expected | Sort-Object)
    if (@(Compare-Object -ReferenceObject $actual -DifferenceObject $wanted `
                -SyncWindow 0).Count -ne 0) {
        throw "$Label properties are invalid"
    }
}

function Assert-Policy($Policy, $Verifier, $TrustRoot, [string]$Identity, [string]$Issuer) {
    $document = Read-StrictJson $Policy 'OGC runner signature verification policy'
    Assert-ExactProperties $document @(
        'schema_version', 'verifier_id', 'verifier_binary_digest', 'trust_root_digest',
        'certificate_identity_digest', 'certificate_oidc_issuer_digest'
    ) 'OGC runner signature verification policy'
    if ($document.schema_version -ne 1 -or
        [string]$document.verifier_id -cne 'cosign-v3.0.6' -or
        [string]$document.verifier_binary_digest -cne $Verifier.Digest -or
        [string]$document.trust_root_digest -cne $TrustRoot.Digest -or
        [string]$document.certificate_identity_digest -cne (Get-Sha256Text $Identity) -or
        [string]$document.certificate_oidc_issuer_digest -cne (Get-Sha256Text $Issuer)) {
        throw 'OGC runner signature verification policy is invalid'
    }
}

function Assert-Statement($Statement, [string]$Source, [string]$Image, [string]$RunnerIdentity) {
    $document = Read-StrictJson $Statement 'OGC runner execution statement'
    Assert-ExactProperties $document @(
        'schema_version', 'source_commit', 'candidate_image_digest', 'suite_policy_sha256',
        'teamengine_version', 'teamengine_commit', 'runner_environment_digest',
        'runner_identity_digest', 'reports'
    ) 'OGC runner execution statement'
    if ($document.schema_version -ne 2 -or
        [string]$document.source_commit -cne $Source -or
        [string]$document.candidate_image_digest -cne $Image -or
        [string]$document.runner_identity_digest -cne $RunnerIdentity -or
        @($document.reports).Count -ne 7) {
        throw 'OGC runner execution statement identity is invalid'
    }
}

function Invoke-SelfTest {
    $root = Join-Path ([IO.Path]::GetTempPath()) (
        'tastegeo-ogc-runner-signature-' + $PID + '-' + [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($root) | Out-Null
    try {
        $verifierPath = Join-Path $root 'cosign.exe'
        $trustPath = Join-Path $root 'trusted-root.json'
        $policyPath = Join-Path $root 'policy.json'
        [IO.File]::WriteAllText($verifierPath, 'pinned-cosign-self-test', [Text.UTF8Encoding]::new($false))
        [IO.File]::WriteAllText($trustPath, '{"trusted":true}', [Text.UTF8Encoding]::new($false))
        $verifier = Get-Snapshot $verifierPath 256MB 'self-test verifier'
        $trust = Get-Snapshot $trustPath 8MB 'self-test trust root'
        $identity = 'self-test-runner-identity'
        $issuer = 'self-test-runner-issuer'
        [ordered]@{
            schema_version = 1; verifier_id = 'cosign-v3.0.6'
            verifier_binary_digest = $verifier.Digest; trust_root_digest = $trust.Digest
            certificate_identity_digest = Get-Sha256Text $identity
            certificate_oidc_issuer_digest = Get-Sha256Text $issuer
        } | ConvertTo-Json | Set-Content -LiteralPath $policyPath -Encoding utf8NoBOM
        $policy = Get-Snapshot $policyPath 1MB 'self-test policy'
        Assert-Policy $policy $verifier $trust $identity $issuer
        $rejected = $false
        try { Assert-Policy $policy $verifier $trust 'changed-identity' $issuer } catch { $rejected = $true }
        if (-not $rejected) { throw 'OGC runner signature self-test accepted identity drift' }
        [IO.File]::WriteAllText($policyPath,
            '{"schema_version":1,"schema_version":1}', [Text.UTF8Encoding]::new($false))
        $duplicatePolicy = Get-Snapshot $policyPath 1MB 'duplicate-key self-test policy'
        $duplicateRejected = $false
        try { Assert-Policy $duplicatePolicy $verifier $trust $identity $issuer } catch {
            $duplicateRejected = $true
        }
        if (-not $duplicateRejected) { throw 'OGC runner signature self-test accepted duplicate policy keys' }
    } finally {
        if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
    }
    Write-Output 'OGC_CITE_RUNNER_SIGNATURE_POLICY_SELF_TEST=PASS'
    Write-Output 'OGC_CITE_RUNNER_SIGNATURE_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }

$required = @($StatementPath, $SignatureBundlePath, $VerifierBinaryPath,
    $VerificationPolicyPath, $TrustRootPath, $ExpectedSourceCommit,
    $ExpectedCandidateImageDigest, $ExpectedRunnerIdentityDigest)
if (@($required | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'OGC runner signature verification arguments are incomplete'
}
$identity = [Environment]::GetEnvironmentVariable('TASTEGEO_OGC_CITE_CERTIFICATE_IDENTITY', 'Process')
$issuer = [Environment]::GetEnvironmentVariable('TASTEGEO_OGC_CITE_OIDC_ISSUER', 'Process')
if ([string]::IsNullOrWhiteSpace($identity)) {
    throw 'missing environment variable: TASTEGEO_OGC_CITE_CERTIFICATE_IDENTITY'
}
if ([string]::IsNullOrWhiteSpace($issuer)) {
    throw 'missing environment variable: TASTEGEO_OGC_CITE_OIDC_ISSUER'
}

$statement = Get-Snapshot $StatementPath 1MB 'OGC runner execution statement'
$signature = Get-Snapshot $SignatureBundlePath 8MB 'OGC runner Sigstore bundle'
$verifier = Get-Snapshot $VerifierBinaryPath 256MB 'pinned OGC runner verifier'
$policy = Get-Snapshot $VerificationPolicyPath 1MB 'OGC runner verification policy'
$trust = Get-Snapshot $TrustRootPath 8MB 'OGC runner trust root'
Assert-Statement $statement $ExpectedSourceCommit $ExpectedCandidateImageDigest $ExpectedRunnerIdentityDigest
Assert-Policy $policy $verifier $trust $identity $issuer

$version = (& $verifier.Path version 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or $version -notmatch '(?i)(^|[^0-9])v?3\.0\.6([^0-9]|$)') {
    throw 'OGC runner verifier is not pinned Cosign 3.0.6'
}
& $verifier.Path verify-blob --bundle $signature.Path --trusted-root $trust.Path `
    --certificate-identity $identity --certificate-oidc-issuer $issuer $statement.Path *> $null
if ($LASTEXITCODE -ne 0) { throw 'OGC runner cryptographic signature verification failed' }

Assert-Unchanged $statement 1MB 'OGC runner execution statement'
Assert-Unchanged $signature 8MB 'OGC runner Sigstore bundle'
Assert-Unchanged $verifier 256MB 'pinned OGC runner verifier'
Assert-Unchanged $policy 1MB 'OGC runner verification policy'
Assert-Unchanged $trust 8MB 'OGC runner trust root'
Write-Output 'OGC_CITE_RUNNER_SIGNATURE_VERIFIED=1'
Write-Output 'OGC_CITE_RUNNER_SIGNATURE_GATE=PASS'
