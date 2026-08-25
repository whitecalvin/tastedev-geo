param(
    [string]$VerifierBinaryPath,
    [string]$TrustRootPath,
    [string]$OutputDirectory,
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

function Assert-Unchanged($Snapshot, [long]$MaximumBytes, [string]$Label) {
    $current = Get-Snapshot $Snapshot.Path $MaximumBytes $Label
    if ($current.Bytes -ne $Snapshot.Bytes -or $current.Digest -cne $Snapshot.Digest) {
        throw "$Label changed during OGC runner policy preparation"
    }
}

function Get-Sha256Text([string]$Text) {
    $bytes = [Text.Encoding]::UTF8.GetBytes($Text)
    try {
        'sha256:' + [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    } finally { [Array]::Clear($bytes, 0, $bytes.Length) }
}

function Write-Policy {
    param($Verifier, $TrustRoot, [string]$Identity, [string]$Issuer, [string]$Directory)
    if ([string]::IsNullOrWhiteSpace($Identity) -or [string]::IsNullOrWhiteSpace($Issuer)) {
        throw 'OGC runner verification identity policy is incomplete'
    }
    $output = [IO.Path]::GetFullPath($Directory)
    $parent = Split-Path -Parent $output
    if (-not (Test-Path -LiteralPath $parent -PathType Container) -or
        (Test-Path -LiteralPath $output)) { throw 'OGC runner policy output path is invalid' }
    $staging = Join-Path $parent ((Split-Path -Leaf $output) + ".staging-$PID")
    if (Test-Path -LiteralPath $staging) { throw 'OGC runner policy staging already exists' }
    [IO.Directory]::CreateDirectory($staging) | Out-Null
    try {
        $path = Join-Path $staging 'verification-policy.json'
        $policy = [ordered]@{
            schema_version = 1
            verifier_id = 'cosign-v3.0.6'
            verifier_binary_digest = $Verifier.Digest
            trust_root_digest = $TrustRoot.Digest
            certificate_identity_digest = Get-Sha256Text $Identity
            certificate_oidc_issuer_digest = Get-Sha256Text $Issuer
        }
        $json = (($policy | ConvertTo-Json -Depth 4) -replace "`r", '') + "`n"
        [IO.File]::WriteAllText($path, $json, [Text.UTF8Encoding]::new($false))
        $snapshot = Get-Snapshot $path 1MB 'OGC runner verification policy'
        $text = [IO.File]::ReadAllText($snapshot.Path, [Text.UTF8Encoding]::new($false, $true))
        if ($text.Contains($Identity, [StringComparison]::Ordinal) -or
            $text.Contains($Issuer, [StringComparison]::Ordinal)) {
            throw 'OGC runner verification policy materialized raw identity text'
        }
        $document = $text | ConvertFrom-Json -Depth 8
        $properties = @($document.PSObject.Properties.Name | Sort-Object)
        $expected = @('schema_version', 'verifier_id', 'verifier_binary_digest',
            'trust_root_digest', 'certificate_identity_digest',
            'certificate_oidc_issuer_digest' | Sort-Object)
        if (@(Compare-Object $properties $expected -SyncWindow 0).Count -ne 0 -or
            $document.schema_version -ne 1 -or
            [string]$document.verifier_id -cne 'cosign-v3.0.6' -or
            [string]$document.verifier_binary_digest -cne $Verifier.Digest -or
            [string]$document.trust_root_digest -cne $TrustRoot.Digest -or
            [string]$document.certificate_identity_digest -cne (Get-Sha256Text $Identity) -or
            [string]$document.certificate_oidc_issuer_digest -cne (Get-Sha256Text $Issuer)) {
            throw 'persisted OGC runner verification policy is invalid'
        }
        [IO.Directory]::Move($staging, $output)
        $staging = $null
    } finally {
        if ($null -ne $staging -and (Test-Path -LiteralPath $staging)) {
            Remove-Item -LiteralPath $staging -Recurse -Force
        }
    }
}

if ($SelfTest) {
    $temporary = Join-Path ([IO.Path]::GetTempPath()) (
        'tastegeo-ogc-runner-policy-' + $PID + '-' + [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporary) | Out-Null
    try {
        $verifierPath = Join-Path $temporary 'cosign.bin'
        $trustPath = Join-Path $temporary 'trusted-root.json'
        [IO.File]::WriteAllText($verifierPath, 'pinned-verifier-self-test', [Text.UTF8Encoding]::new($false))
        [IO.File]::WriteAllText($trustPath, '{"trusted":true}', [Text.UTF8Encoding]::new($false))
        $verifier = Get-Snapshot $verifierPath 256MB 'self-test verifier'
        $trust = Get-Snapshot $trustPath 8MB 'self-test trust root'
        $output = Join-Path $temporary 'output'
        $identity = 'self-test-identity-not-for-release'
        $issuer = 'self-test-issuer-not-for-release'
        Write-Policy $verifier $trust $identity $issuer $output
        $policy = Get-Snapshot (Join-Path $output 'verification-policy.json') 1MB `
            'self-test verification policy'
        $raw = [IO.File]::ReadAllText($policy.Path)
        if ($raw.Contains($identity, [StringComparison]::Ordinal) -or
            $raw.Contains($issuer, [StringComparison]::Ordinal)) {
            throw 'OGC runner policy self-test leaked raw identity material'
        }
        $overwriteRejected = $false
        try { Write-Policy $verifier $trust $identity $issuer $output } catch {
            $overwriteRejected = $true
        }
        if (-not $overwriteRejected) { throw 'OGC runner policy self-test accepted overwrite' }
    } finally {
        if (Test-Path -LiteralPath $temporary) {
            Remove-Item -LiteralPath $temporary -Recurse -Force
        }
    }
    Write-Output 'OGC_CITE_RUNNER_POLICY_REDACTION_SELF_TEST=PASS'
    Write-Output 'OGC_CITE_RUNNER_POLICY_CREATE_NEW_SELF_TEST=PASS'
    Write-Output 'OGC_CITE_RUNNER_POLICY_SELF_TEST=PASS'
    exit 0
}

if (@($VerifierBinaryPath, $TrustRootPath, $OutputDirectory |
        Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'OGC runner verification policy arguments are incomplete'
}
$identity = [Environment]::GetEnvironmentVariable(
    'TASTEGEO_OGC_CITE_CERTIFICATE_IDENTITY', 'Process')
$issuer = [Environment]::GetEnvironmentVariable(
    'TASTEGEO_OGC_CITE_OIDC_ISSUER', 'Process')
if ([string]::IsNullOrWhiteSpace($identity)) {
    throw 'missing environment variable: TASTEGEO_OGC_CITE_CERTIFICATE_IDENTITY'
}
if ([string]::IsNullOrWhiteSpace($issuer)) {
    throw 'missing environment variable: TASTEGEO_OGC_CITE_OIDC_ISSUER'
}
$verifier = Get-Snapshot $VerifierBinaryPath 256MB 'pinned OGC runner verifier'
$trust = Get-Snapshot $TrustRootPath 8MB 'OGC runner trust root'
$version = (& $verifier.Path version 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or $version -notmatch '(?i)(^|[^0-9])v?3\.0\.6([^0-9]|$)') {
    throw 'OGC runner verifier is not pinned Cosign 3.0.6'
}
Assert-Unchanged $verifier 256MB 'pinned OGC runner verifier'
Assert-Unchanged $trust 8MB 'OGC runner trust root'
Write-Policy $verifier $trust $identity $issuer $OutputDirectory
Assert-Unchanged $verifier 256MB 'pinned OGC runner verifier'
Assert-Unchanged $trust 8MB 'OGC runner trust root'
Write-Output 'OGC_CITE_RUNNER_POLICY_COUNT=1'
Write-Output 'OGC_CITE_RUNNER_POLICY_GATE=PASS'
