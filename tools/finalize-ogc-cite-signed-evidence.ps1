param(
    [string]$SigningRequestDirectory,
    [string]$SignatureBundlePath,
    [string]$VerifierBinaryPath,
    [string]$VerificationPolicyPath,
    [string]$TrustRootPath,
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$suitePolicyPath = Join-Path $PSScriptRoot '..\docs\ogc-cite-suite-policy.json'

function Get-Snapshot {
    param([string]$Path, [long]$MaximumBytes, [string]$Label)
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or
        $item.Length -gt $MaximumBytes) { throw "$Label is not a bounded regular file" }
    [pscustomobject]@{
        Path = $item.FullName
        Bytes = [long]$item.Length
        Sha256 = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-Unchanged($Snapshot, [long]$MaximumBytes, [string]$Label) {
    $current = Get-Snapshot $Snapshot.Path $MaximumBytes $Label
    if ($current.Bytes -ne $Snapshot.Bytes -or $current.Sha256 -cne $Snapshot.Sha256) {
        throw "$Label changed during OGC signed-evidence finalization"
    }
}

function Assert-UniqueJsonKeys {
    param([System.Text.Json.JsonElement]$Element, [int]$Depth = 0)
    if ($Depth -gt 32) { throw 'OGC signed-evidence JSON depth exceeds policy' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) { throw 'OGC signed-evidence JSON contains a duplicate key' }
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
            [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant() -cne
                $Snapshot.Sha256) { throw "$Label changed before parsing" }
        $options = [System.Text.Json.JsonDocumentOptions]::new()
        $options.MaxDepth = 32
        $document = [System.Text.Json.JsonDocument]::Parse($memory, $options)
        Assert-UniqueJsonKeys $document.RootElement
        $text = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
        return $text | ConvertFrom-Json -Depth 32
    } catch { throw "$Label is not strict immutable JSON" } finally {
        if ($null -ne $document) { $document.Dispose() }
        $memory.Dispose()
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Assert-ExactProperties($Value, [string[]]$Expected, [string]$Label) {
    $actual = @($Value.PSObject.Properties.Name | Sort-Object)
    $wanted = @($Expected | Sort-Object)
    if (@(Compare-Object $actual $wanted -SyncWindow 0).Count -ne 0) {
        throw "$Label properties are invalid"
    }
}

function Resolve-ConfinedChild([string]$Root, [string]$Relative, [string]$Label) {
    if ([string]::IsNullOrWhiteSpace($Relative) -or [IO.Path]::IsPathRooted($Relative) -or
        $Relative -match '(^|[\\/])\.\.([\\/]|$)') { throw "$Label path is invalid" }
    $rootPath = [IO.Path]::GetFullPath($Root).TrimEnd([IO.Path]::DirectorySeparatorChar)
    $path = [IO.Path]::GetFullPath((Join-Path $rootPath (
                $Relative.Replace('/', [IO.Path]::DirectorySeparatorChar))))
    if (-not $path.StartsWith($rootPath + [IO.Path]::DirectorySeparatorChar,
            [StringComparison]::OrdinalIgnoreCase)) { throw "$Label escapes the request directory" }
    $path
}

function Write-NewJson([string]$Path, $Value) {
    if (Test-Path -LiteralPath $Path) { throw 'OGC signed-evidence output overwrite is forbidden' }
    $json = (($Value | ConvertTo-Json -Depth 32) -replace "`r", '') + "`n"
    [IO.File]::WriteAllText($Path, $json, [Text.UTF8Encoding]::new($false))
}

function Copy-BoundFile($Snapshot, [string]$Destination, [string]$Label) {
    if (Test-Path -LiteralPath $Destination) { throw 'OGC signed-evidence output overwrite is forbidden' }
    [IO.File]::Copy($Snapshot.Path, $Destination, $false)
    $copy = Get-Snapshot $Destination $Snapshot.Bytes $Label
    if ($copy.Bytes -ne $Snapshot.Bytes -or $copy.Sha256 -cne $Snapshot.Sha256) {
        throw "$Label copy differs from its source"
    }
}

function Finalize-Evidence {
    param(
        [string]$RequestDirectory, [string]$SignaturePath, [string]$VerifierPath,
        [string]$PolicyPath, [string]$TrustedRootPath, [string]$Destination
    )
    $requestRoot = Get-Item -LiteralPath $RequestDirectory -Force -ErrorAction Stop
    if (-not $requestRoot.PSIsContainer -or $null -ne $requestRoot.LinkType) {
        throw 'OGC signing request root is invalid'
    }
    $requestSnapshot = Get-Snapshot (Join-Path $requestRoot.FullName 'signing-request.json') `
        1MB 'OGC signing request manifest'
    $statementSnapshot = Get-Snapshot (Join-Path $requestRoot.FullName 'execution-statement.json') `
        1MB 'OGC runner execution statement'
    $request = Read-StrictJson $requestSnapshot 'OGC signing request manifest'
    $statement = Read-StrictJson $statementSnapshot 'OGC runner execution statement'
    Assert-ExactProperties $request @(
        'schema_version', 'status', 'release_eligible', 'source_commit', 'runner_source_commit',
        'candidate_image_digest', 'candidate_runtime_image_digest', 'runtime_archive_digest',
        'statement_path', 'statement_sha256', 'statement_bytes', 'runner_identity_digest',
        'runner_environment_digest', 'report_count', 'signature_required'
    ) 'OGC signing request manifest'
    Assert-ExactProperties $statement @(
        'schema_version', 'source_commit', 'candidate_image_digest', 'suite_policy_sha256',
        'teamengine_version', 'teamengine_commit', 'runner_environment_digest',
        'runner_identity_digest', 'reports'
    ) 'OGC runner execution statement'
    if ($request.schema_version -ne 1 -or [string]$request.status -cne 'awaiting_signature' -or
        [bool]$request.release_eligible -or -not [bool]$request.signature_required -or
        [string]$request.statement_path -cne 'execution-statement.json' -or
        [string]$request.statement_sha256 -cne ('sha256:' + $statementSnapshot.Sha256) -or
        [uint64]$request.statement_bytes -ne [uint64]$statementSnapshot.Bytes -or
        $statement.schema_version -ne 2 -or
        [string]$statement.source_commit -cne [string]$request.source_commit -or
        [string]$statement.candidate_image_digest -cne [string]$request.candidate_image_digest -or
        [string]$statement.runner_environment_digest -cne [string]$request.runner_environment_digest -or
        [string]$statement.runner_identity_digest -cne [string]$request.runner_identity_digest -or
        [uint16]$request.report_count -ne 7 -or @($statement.reports).Count -ne 7) {
        throw 'OGC signing request and execution statement binding is invalid'
    }
    $suitePolicy = Get-Snapshot $suitePolicyPath 1MB 'OGC CITE suite policy'
    if ([string]$statement.suite_policy_sha256 -cne ('sha256:' + $suitePolicy.Sha256)) {
        throw 'OGC signing request suite policy differs from the checked-in policy'
    }
    $signature = Get-Snapshot $SignaturePath 8MB 'OGC runner Sigstore bundle'
    $verifier = Get-Snapshot $VerifierPath 256MB 'pinned OGC runner verifier'
    $verificationPolicy = Get-Snapshot $PolicyPath 1MB 'OGC runner verification policy'
    $trustRoot = Get-Snapshot $TrustedRootPath 8MB 'OGC runner trust root'
    $reportSnapshots = @()
    $seen = @{}
    foreach ($report in @($statement.reports)) {
        Assert-ExactProperties $report @(
            'report_id', 'case_id', 'service', 'version', 'suite_id', 'suite_version',
            'suite_commit', 'format', 'path', 'sha256', 'bytes'
        ) 'OGC runner report record'
        $relative = [string]$report.path
        if ($seen.ContainsKey($relative) -or $relative -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,127}\.(xml|rdf)$') {
            throw 'OGC runner report path is invalid or duplicated'
        }
        $seen[$relative] = $true
        $path = Resolve-ConfinedChild $requestRoot.FullName $relative 'OGC runner report'
        $snapshot = Get-Snapshot $path 32MB 'OGC runner report'
        if ($snapshot.Bytes -ne [uint64]$report.bytes -or $snapshot.Sha256 -cne [string]$report.sha256) {
            throw 'OGC runner report differs from the execution statement'
        }
        $reportSnapshots += [pscustomobject]@{ Relative = $relative; Snapshot = $snapshot }
    }

    $verificationOutput = (& (Join-Path $PSScriptRoot 'verify-ogc-cite-runner-signature.ps1') `
            -StatementPath $statementSnapshot.Path -SignatureBundlePath $signature.Path `
            -VerifierBinaryPath $verifier.Path -VerificationPolicyPath $verificationPolicy.Path `
            -TrustRootPath $trustRoot.Path -ExpectedSourceCommit ([string]$request.source_commit) `
            -ExpectedCandidateImageDigest ([string]$request.candidate_image_digest) `
            -ExpectedRunnerIdentityDigest ([string]$request.runner_identity_digest) 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $verificationOutput -notmatch 'OGC_CITE_RUNNER_SIGNATURE_VERIFIED=1' -or
        $verificationOutput -notmatch 'OGC_CITE_RUNNER_SIGNATURE_GATE=PASS') {
        throw 'OGC runner signature verification failed before evidence finalization'
    }

    $output = [IO.Path]::GetFullPath($Destination)
    $parent = Split-Path -Parent $output
    if (-not (Test-Path -LiteralPath $parent -PathType Container) -or
        (Test-Path -LiteralPath $output)) { throw 'OGC signed-evidence output path is invalid' }
    $staging = Join-Path $parent ((Split-Path -Leaf $output) + ".staging-$PID")
    if (Test-Path -LiteralPath $staging) { throw 'OGC signed-evidence staging already exists' }
    [IO.Directory]::CreateDirectory($staging) | Out-Null
    try {
        Copy-BoundFile $statementSnapshot (Join-Path $staging 'execution-statement.json') `
            'OGC runner execution statement'
        Copy-BoundFile $signature (Join-Path $staging 'execution-statement.sigstore.json') `
            'OGC runner Sigstore bundle'
        foreach ($report in $reportSnapshots) {
            Copy-BoundFile $report.Snapshot (Join-Path $staging $report.Relative) 'OGC runner report'
        }
        $manifest = [ordered]@{
            schema_version = 3
            source_commit = [string]$statement.source_commit
            candidate_image_digest = [string]$statement.candidate_image_digest
            suite_policy_sha256 = [string]$statement.suite_policy_sha256
            teamengine_version = [string]$statement.teamengine_version
            teamengine_commit = [string]$statement.teamengine_commit
            runner_environment_digest = [string]$statement.runner_environment_digest
            runner_attestation = [ordered]@{
                statement_path = 'execution-statement.json'
                statement_sha256 = $statementSnapshot.Sha256
                statement_bytes = $statementSnapshot.Bytes
                signature_path = 'execution-statement.sigstore.json'
                signature_sha256 = $signature.Sha256
                signature_bytes = $signature.Bytes
                signature_verification = 'verified'
                runner_identity_digest = [string]$statement.runner_identity_digest
                verifier_digest = 'sha256:' + $verifier.Sha256
                trust_root_digest = 'sha256:' + $trustRoot.Sha256
            }
            reports = @($statement.reports)
        }
        Write-NewJson (Join-Path $staging 'manifest.json') $manifest
        $gateOutput = (& (Join-Path $PSScriptRoot 'test-ogc-cite-evidence.ps1') `
                -ManifestPath (Join-Path $staging 'manifest.json') -EvidenceRoot $staging `
                -ExpectedSourceCommit ([string]$request.source_commit) `
                -ExpectedImageDigest ([string]$request.candidate_image_digest) `
                -RunnerVerifierBinaryPath $verifier.Path `
                -RunnerVerificationPolicyPath $verificationPolicy.Path `
                -RunnerTrustRootPath $trustRoot.Path 2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or $gateOutput -notmatch 'OGC_CITE_EXTERNAL_REPORT_PASS=7' -or
            $gateOutput -notmatch 'OGC_CITE_EXTERNAL_PASS=4' -or
            $gateOutput -notmatch 'OGC_CITE_EVIDENCE_GATE=PASS') {
            throw 'finalized OGC CITE evidence failed strict release intake'
        }
        Assert-Unchanged $requestSnapshot 1MB 'OGC signing request manifest'
        Assert-Unchanged $statementSnapshot 1MB 'OGC runner execution statement'
        Assert-Unchanged $signature 8MB 'OGC runner Sigstore bundle'
        Assert-Unchanged $verifier 256MB 'pinned OGC runner verifier'
        Assert-Unchanged $verificationPolicy 1MB 'OGC runner verification policy'
        Assert-Unchanged $trustRoot 8MB 'OGC runner trust root'
        foreach ($report in $reportSnapshots) {
            Assert-Unchanged $report.Snapshot 32MB 'OGC runner report'
        }
        [IO.Directory]::Move($staging, $output)
        $staging = $null
    } finally {
        if ($null -ne $staging -and (Test-Path -LiteralPath $staging)) {
            Remove-Item -LiteralPath $staging -Recurse -Force
        }
    }
    Write-Output 'OGC_CITE_SIGNED_EVIDENCE_REPORT_COUNT=7'
    Write-Output 'OGC_CITE_SIGNED_EVIDENCE_GATE=PASS'
}

if ($SelfTest) {
    $output = (& (Join-Path $PSScriptRoot 'verify-ogc-cite-runner-signature.ps1') `
            -SelfTest 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $output -notmatch 'OGC_CITE_RUNNER_SIGNATURE_SELF_TEST=PASS') {
        throw 'OGC signed-evidence finalizer dependency self-test failed'
    }
    $source = Get-Content -LiteralPath $PSCommandPath -Raw
    foreach ($contract in @(
            'signature_verification = ''verified''', 'verify-ogc-cite-runner-signature.ps1',
            'test-ogc-cite-evidence.ps1', '[IO.Directory]::Move($staging, $output)',
            'OGC_CITE_SIGNED_EVIDENCE_GATE=PASS')) {
        if (-not $source.Contains($contract, [StringComparison]::Ordinal)) {
            throw 'OGC signed-evidence finalizer source contract is incomplete'
        }
    }
    $temporary = Join-Path ([IO.Path]::GetTempPath()) (
        'tastegeo-ogc-signed-finalizer-' + $PID + '-' + [guid]::NewGuid().ToString('N'))
    $requestRoot = Join-Path $temporary 'request'
    [IO.Directory]::CreateDirectory($requestRoot) | Out-Null
    try {
        $policy = Get-Content -LiteralPath $suitePolicyPath -Raw | ConvertFrom-Json -Depth 16
        $policyDigest = 'sha256:' + (
            Get-FileHash -LiteralPath $suitePolicyPath -Algorithm SHA256).Hash.ToLowerInvariant()
        $reports = @()
        foreach ($pin in @($policy.reports)) {
            $relative = ([string]$pin.report_id) + '.xml'
            $path = Join-Path $requestRoot $relative
            [IO.File]::WriteAllText($path, '<unsigned-self-test/>', [Text.UTF8Encoding]::new($false))
            $reports += [ordered]@{
                report_id = [string]$pin.report_id; case_id = [string]$pin.case_id
                service = [string]$pin.service; version = [string]$pin.protocol_version
                suite_id = [string]$pin.suite_id; suite_version = [string]$pin.suite_version
                suite_commit = [string]$pin.suite_commit; format = 'testng-xml'; path = $relative
                sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
                bytes = (Get-Item -LiteralPath $path).Length
            }
        }
        $sourceCommit = 'a' * 40
        $imageDigest = 'sha256:' + ('b' * 64)
        $runnerIdentity = 'sha256:' + ('c' * 64)
        $environmentDigest = 'sha256:' + ('d' * 64)
        $statementPath = Join-Path $requestRoot 'execution-statement.json'
        Write-NewJson $statementPath ([ordered]@{
                schema_version = 2; source_commit = $sourceCommit
                candidate_image_digest = $imageDigest; suite_policy_sha256 = $policyDigest
                teamengine_version = [string]$policy.teamengine.version
                teamengine_commit = [string]$policy.teamengine.commit
                runner_environment_digest = $environmentDigest
                runner_identity_digest = $runnerIdentity; reports = $reports
            })
        $statementSnapshot = Get-Snapshot $statementPath 1MB 'self-test execution statement'
        Write-NewJson (Join-Path $requestRoot 'signing-request.json') ([ordered]@{
                schema_version = 1; status = 'awaiting_signature'; release_eligible = $false
                source_commit = $sourceCommit; runner_source_commit = 'e' * 40
                candidate_image_digest = $imageDigest
                candidate_runtime_image_digest = 'sha256:' + ('f' * 64)
                runtime_archive_digest = 'sha256:' + ('1' * 64)
                statement_path = 'execution-statement.json'
                statement_sha256 = 'sha256:' + $statementSnapshot.Sha256
                statement_bytes = $statementSnapshot.Bytes; runner_identity_digest = $runnerIdentity
                runner_environment_digest = $environmentDigest; report_count = 7
                signature_required = $true
            })
        $unsignedOutput = Join-Path $temporary 'unsigned-output'
        $unsignedRejected = $false
        try {
            Finalize-Evidence $requestRoot (Join-Path $temporary 'missing-signature.json') `
                (Join-Path $temporary 'missing-verifier') (Join-Path $temporary 'missing-policy.json') `
                (Join-Path $temporary 'missing-trust-root.json') $unsignedOutput
        } catch { $unsignedRejected = $true }
        if (-not $unsignedRejected -or (Test-Path -LiteralPath $unsignedOutput)) {
            throw 'OGC signed-evidence finalizer accepted an unsigned request'
        }
    } finally {
        if (Test-Path -LiteralPath $temporary) {
            Remove-Item -LiteralPath $temporary -Recurse -Force
        }
    }
    Write-Output 'OGC_CITE_SIGNED_EVIDENCE_UNSIGNED_REJECTION_SELF_TEST=PASS'
    Write-Output 'OGC_CITE_SIGNED_EVIDENCE_CREATE_NEW_SELF_TEST=PASS'
    Write-Output 'OGC_CITE_SIGNED_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

if (@($SigningRequestDirectory, $SignatureBundlePath, $VerifierBinaryPath,
        $VerificationPolicyPath, $TrustRootPath, $OutputDirectory |
        Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'OGC signed-evidence finalizer arguments are incomplete'
}
Finalize-Evidence $SigningRequestDirectory $SignatureBundlePath $VerifierBinaryPath `
    $VerificationPolicyPath $TrustRootPath $OutputDirectory
