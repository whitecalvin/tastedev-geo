param(
    [string]$ManifestPath,
    [string]$EvidenceRoot,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedImageDigest,
    [string]$RunnerVerifierBinaryPath,
    [string]$RunnerVerificationPolicyPath,
    [string]$RunnerTrustRootPath,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$suitePolicyPath = Join-Path (Split-Path -Parent $PSScriptRoot) 'docs\ogc-cite-suite-policy.json'
$requiredReports = [ordered]@{
    'CITE-001-WMS11' = [ordered]@{ case_id = 'CITE-001'; service = 'WMS'; version = '1.1.1'; suite_id = 'ets-wms11' }
    'CITE-001-WMS13' = [ordered]@{ case_id = 'CITE-001'; service = 'WMS'; version = '1.3.0'; suite_id = 'ets-wms13' }
    'CITE-002-WFS10' = [ordered]@{ case_id = 'CITE-002'; service = 'WFS'; version = '1.0.0'; suite_id = 'ets-wfs10' }
    'CITE-002-WFS11' = [ordered]@{ case_id = 'CITE-002'; service = 'WFS'; version = '1.1.0'; suite_id = 'ets-wfs11' }
    'CITE-002-WFS20' = [ordered]@{ case_id = 'CITE-002'; service = 'WFS'; version = '2.0.0'; suite_id = 'ets-wfs20' }
    'CITE-003-WMTS10' = [ordered]@{ case_id = 'CITE-003'; service = 'WMTS'; version = '1.0.0'; suite_id = 'ets-wmts10' }
    'CITE-004-WCS10' = [ordered]@{ case_id = 'CITE-004'; service = 'WCS'; version = '1.0.0'; suite_id = 'ets-wcs10' }
}
$requiredCases = @('CITE-001', 'CITE-002', 'CITE-003', 'CITE-004')

function Assert-ExactProperties {
    param([object]$Value, [string[]]$Expected, [string]$Label)
    $actual = @($Value.PSObject.Properties.Name | Sort-Object)
    $wanted = @($Expected | Sort-Object)
    if (@(Compare-Object $actual $wanted -SyncWindow 0).Count -ne 0) {
        throw "$Label properties are invalid"
    }
}

function Assert-UniqueJsonKeys {
    param([Parameter(Mandatory)] [System.Text.Json.JsonElement]$Element, [int]$Depth = 0)
    if ($Depth -gt 32) { throw 'OGC CITE manifest JSON depth exceeds policy' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) { throw 'OGC CITE manifest contains a duplicate key' }
            Assert-UniqueJsonKeys $property.Value ($Depth + 1)
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        foreach ($item in $Element.EnumerateArray()) {
            Assert-UniqueJsonKeys $item ($Depth + 1)
        }
    }
}

function Read-StrictManifest([string]$Path) {
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        if ($stream.Length -le 0 -or $stream.Length -gt 1MB) {
            throw 'OGC CITE manifest is not a bounded regular file'
        }
        $bytes = [byte[]]::new([int]$stream.Length)
        $offset = 0
        while ($offset -lt $bytes.Length) {
            $read = $stream.Read($bytes, $offset, $bytes.Length - $offset)
            if ($read -eq 0) { throw 'OGC CITE manifest ended before its declared length' }
            $offset += $read
        }
    } finally {
        $stream.Dispose()
    }
    $jsonDocument = $null
    $memory = [IO.MemoryStream]::new($bytes, $false)
    try {
        $options = [System.Text.Json.JsonDocumentOptions]::new()
        $options.MaxDepth = 32
        $options.CommentHandling = [System.Text.Json.JsonCommentHandling]::Disallow
        $options.AllowTrailingCommas = $false
        $jsonDocument = [System.Text.Json.JsonDocument]::Parse($memory, $options)
        Assert-UniqueJsonKeys $jsonDocument.RootElement
        $text = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
        return $text | ConvertFrom-Json -Depth 32
    } catch {
        throw 'OGC CITE manifest is not strict JSON'
    } finally {
        if ($null -ne $jsonDocument) { $jsonDocument.Dispose() }
        $memory.Dispose()
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

$suitePolicyItem = Get-Item -LiteralPath $suitePolicyPath -Force -ErrorAction Stop
if ($suitePolicyItem.PSIsContainer -or $null -ne $suitePolicyItem.LinkType -or
    $suitePolicyItem.Length -le 0 -or $suitePolicyItem.Length -gt 1MB) {
    throw 'OGC CITE suite policy is not a bounded regular file'
}
$suitePolicy = Read-StrictManifest $suitePolicyItem.FullName
$suitePolicyDigest = 'sha256:' + (
    Get-FileHash -LiteralPath $suitePolicyItem.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
Assert-ExactProperties $suitePolicy @('schema_version', 'organization', 'teamengine', 'reports') `
    'OGC CITE suite policy'
Assert-ExactProperties $suitePolicy.teamengine @('suite_id', 'version', 'commit') `
    'OGC CITE TEAM Engine policy'
if ($suitePolicy.schema_version -ne 1 -or
    [string]$suitePolicy.organization -cne 'opengeospatial' -or
    [string]$suitePolicy.teamengine.suite_id -cne 'teamengine' -or
    [string]$suitePolicy.teamengine.version -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$' -or
    [string]$suitePolicy.teamengine.commit -notmatch '^[0-9a-f]{40}$' -or
    @($suitePolicy.reports).Count -ne $requiredReports.Count) {
    throw 'OGC CITE suite policy metadata is invalid'
}
$seenPolicyReports = @{}
foreach ($policyReport in @($suitePolicy.reports)) {
    Assert-ExactProperties $policyReport @(
        'report_id', 'case_id', 'service', 'protocol_version', 'suite_id',
        'suite_version', 'suite_commit'
    ) 'OGC CITE suite policy report'
    $reportId = [string]$policyReport.report_id
    if (-not $requiredReports.Contains($reportId) -or $seenPolicyReports.ContainsKey($reportId)) {
        throw 'OGC CITE suite policy report identity is invalid or duplicated'
    }
    $required = $requiredReports[$reportId]
    if ([string]$policyReport.case_id -cne $required.case_id -or
        [string]$policyReport.service -cne $required.service -or
        [string]$policyReport.protocol_version -cne $required.version -or
        [string]$policyReport.suite_id -cne $required.suite_id -or
        [string]$policyReport.suite_version -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$' -or
        [string]$policyReport.suite_commit -notmatch '^[0-9a-f]{40}$') {
        throw 'OGC CITE suite policy report mapping is invalid'
    }
    $required.suite_version = [string]$policyReport.suite_version
    $required.suite_commit = [string]$policyReport.suite_commit
    $seenPolicyReports[$reportId] = $true
}

function Read-BoundEvidenceJson {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [uint64]$ExpectedBytes,
        [Parameter(Mandatory)] [string]$ExpectedSha256
    )
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        if ($stream.Length -le 0 -or $stream.Length -gt 1MB -or
            [uint64]$stream.Length -ne $ExpectedBytes) {
            throw 'OGC CITE execution statement byte binding is invalid'
        }
        $bytes = [byte[]]::new([int]$stream.Length)
        $offset = 0
        while ($offset -lt $bytes.Length) {
            $read = $stream.Read($bytes, $offset, $bytes.Length - $offset)
            if ($read -eq 0) { throw 'OGC CITE execution statement ended before its declared length' }
            $offset += $read
        }
    } finally {
        $stream.Dispose()
    }
    try {
        $actual = [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
        if ($actual -cne $ExpectedSha256) {
            throw 'OGC CITE execution statement hash binding is invalid'
        }
        $memory = [IO.MemoryStream]::new($bytes, $false)
        $jsonDocument = $null
        try {
            $options = [System.Text.Json.JsonDocumentOptions]::new()
            $options.MaxDepth = 32
            $options.CommentHandling = [System.Text.Json.JsonCommentHandling]::Disallow
            $options.AllowTrailingCommas = $false
            $jsonDocument = [System.Text.Json.JsonDocument]::Parse($memory, $options)
            Assert-UniqueJsonKeys $jsonDocument.RootElement
            $text = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
            return $text | ConvertFrom-Json -Depth 32
        } catch {
            throw 'OGC CITE execution statement is not strict JSON'
        } finally {
            if ($null -ne $jsonDocument) { $jsonDocument.Dispose() }
            $memory.Dispose()
        }
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Test-BoundOpaqueEvidence {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [uint64]$ExpectedBytes,
        [Parameter(Mandatory)] [string]$ExpectedSha256
    )
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        if ($stream.Length -le 0 -or $stream.Length -gt 1MB -or
            [uint64]$stream.Length -ne $ExpectedBytes) {
            throw 'OGC CITE runner signature byte binding is invalid'
        }
        $bytes = [byte[]]::new([int]$stream.Length)
        $offset = 0
        while ($offset -lt $bytes.Length) {
            $read = $stream.Read($bytes, $offset, $bytes.Length - $offset)
            if ($read -eq 0) { throw 'OGC CITE runner signature ended before its declared length' }
            $offset += $read
        }
    } finally {
        $stream.Dispose()
    }
    try {
        $actual = [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
        if ($actual -cne $ExpectedSha256) { throw 'OGC CITE runner signature hash binding is invalid' }
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Read-BoundEvidenceXml {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [uint64]$ExpectedBytes,
        [Parameter(Mandatory)] [string]$ExpectedSha256
    )
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        if ($stream.Length -le 0 -or $stream.Length -gt 32MB -or [uint64]$stream.Length -ne $ExpectedBytes) {
            throw 'OGC CITE report byte binding is invalid'
        }
        $bytes = [byte[]]::new([int]$stream.Length)
        $offset = 0
        while ($offset -lt $bytes.Length) {
            $read = $stream.Read($bytes, $offset, $bytes.Length - $offset)
            if ($read -eq 0) { throw 'OGC CITE report ended before its declared length' }
            $offset += $read
        }
    } finally {
        $stream.Dispose()
    }
    $actualSha256 = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    if ($actualSha256 -cne $ExpectedSha256) { throw 'OGC CITE report hash binding is invalid' }

    $settings = [System.Xml.XmlReaderSettings]::new()
    $settings.DtdProcessing = [System.Xml.DtdProcessing]::Prohibit
    $settings.XmlResolver = $null
    $settings.MaxCharactersInDocument = 32MB
    $settings.MaxCharactersFromEntities = 0
    $depthStream = [IO.MemoryStream]::new($bytes, $false)
    $depthReader = [System.Xml.XmlReader]::Create($depthStream, $settings)
    try {
        while ($depthReader.Read()) {
            if ($depthReader.Depth -gt 128) { throw 'OGC CITE report XML depth exceeds policy' }
        }
    } finally {
        $depthReader.Dispose()
        $depthStream.Dispose()
    }

    $documentStream = [IO.MemoryStream]::new($bytes, $false)
    $reader = [System.Xml.XmlReader]::Create($documentStream, $settings)
    try {
        $document = [System.Xml.XmlDocument]::new()
        $document.XmlResolver = $null
        $document.Load($reader)
        return $document
    } finally {
        $reader.Dispose()
        $documentStream.Dispose()
    }
}

function Read-NonNegativeInteger {
    param([string]$Value, [string]$Label)
    [uint64]$parsed = 0
    if ([string]::IsNullOrWhiteSpace($Value) -or -not [uint64]::TryParse($Value, [ref]$parsed)) {
        throw "$Label is invalid"
    }
    return $parsed
}

function Test-TestNgResult([System.Xml.XmlDocument]$Document) {
    if ($Document.DocumentElement.LocalName -cne 'testng-results') {
        throw 'TestNG evidence root is invalid'
    }
    $passed = Read-NonNegativeInteger $Document.DocumentElement.GetAttribute('passed') 'TestNG passed count'
    $failed = Read-NonNegativeInteger $Document.DocumentElement.GetAttribute('failed') 'TestNG failed count'
    $skipped = Read-NonNegativeInteger $Document.DocumentElement.GetAttribute('skipped') 'TestNG skipped count'
    $ignored = 0
    if ($Document.DocumentElement.HasAttribute('ignored')) {
        $ignored = Read-NonNegativeInteger $Document.DocumentElement.GetAttribute('ignored') 'TestNG ignored count'
    }
    $total = Read-NonNegativeInteger $Document.DocumentElement.GetAttribute('total') 'TestNG total count'
    if ($passed -eq 0 -or $failed -ne 0 -or $ignored -ne 0 -or
        $total -ne ($passed + $failed + $skipped + $ignored)) {
        throw 'TestNG conformance verdict is not release eligible'
    }
}

function Test-CtlResult([System.Xml.XmlDocument]$Document) {
    if ($Document.DocumentElement.LocalName -cne 'execution') { throw 'CTL evidence root is invalid' }
    $logs = @($Document.DocumentElement.SelectNodes('./*[local-name()="log"]'))
    if ($logs.Count -eq 0) { throw 'CTL evidence has no test logs' }
    $verdicts = @()
    foreach ($log in $logs) {
        $end = $log.SelectSingleNode('.//*[local-name()="endtest"]')
        if ($null -eq $end) { throw 'CTL evidence log has no verdict' }
        [uint64]$code = Read-NonNegativeInteger $end.GetAttribute('result') 'CTL verdict'
        if ($code -lt 1 -or $code -gt 6) { throw 'CTL verdict code is invalid' }
        $verdicts += $code
    }
    if ($verdicts[0] -ne 1 -or
        @($verdicts | Where-Object { $_ -notin @(1, 3) }).Count -ne 0) {
        throw 'CTL conformance verdict is not release eligible'
    }
}

function Test-EarlResult([System.Xml.XmlDocument]$Document) {
    if ($Document.DocumentElement.LocalName -cne 'RDF') { throw 'EARL evidence root is invalid' }
    $manager = [System.Xml.XmlNamespaceManager]::new($Document.NameTable)
    $manager.AddNamespace('cite', 'http://cite.opengeospatial.org/')
    $runs = @($Document.SelectNodes('//cite:TestRun', $manager))
    if ($runs.Count -ne 1) { throw 'EARL evidence must contain exactly one test run' }
    $passedNode = $runs[0].SelectSingleNode('./cite:testsPassed', $manager)
    $failedNode = $runs[0].SelectSingleNode('./cite:testsFailed', $manager)
    $skippedNode = $runs[0].SelectSingleNode('./cite:testsSkipped', $manager)
    if ($null -eq $passedNode -or $null -eq $failedNode -or $null -eq $skippedNode) {
        throw 'EARL verdict counters are incomplete'
    }
    $passed = Read-NonNegativeInteger $passedNode.InnerText 'EARL passed count'
    $failed = Read-NonNegativeInteger $failedNode.InnerText 'EARL failed count'
    $skipped = Read-NonNegativeInteger $skippedNode.InnerText 'EARL skipped count'
    if ($passed -eq 0 -or $failed -ne 0) {
        throw 'EARL conformance verdict is not release eligible'
    }
}

function Test-CiteEvidence {
    param(
        [Parameter(Mandatory)] [string]$Manifest,
        [Parameter(Mandatory)] [string]$Root,
        [Parameter(Mandatory)] [string]$SourceCommit,
        [Parameter(Mandatory)] [string]$ImageDigest
    )
    if (-not (Test-Path -LiteralPath $Manifest -PathType Leaf) -or
        -not (Test-Path -LiteralPath $Root -PathType Container)) {
        throw 'OGC CITE evidence inputs are missing'
    }
    $rootItem = Get-Item -LiteralPath $Root -Force
    $manifestItem = Get-Item -LiteralPath $Manifest -Force
    if ($null -ne $rootItem.LinkType -or $null -ne $manifestItem.LinkType -or
        $manifestItem.Length -le 0 -or $manifestItem.Length -gt 1MB) {
        throw 'OGC CITE evidence input shape is invalid'
    }
    $rootPath = [IO.Path]::GetFullPath($rootItem.FullName).TrimEnd([IO.Path]::DirectorySeparatorChar)
    $evidence = Read-StrictManifest $manifestItem.FullName
    Assert-ExactProperties $evidence @(
        'schema_version', 'source_commit', 'candidate_image_digest', 'suite_policy_sha256',
        'teamengine_version',
        'teamengine_commit',
        'runner_environment_digest', 'runner_attestation', 'reports'
    ) 'OGC CITE manifest'
    if ($evidence.schema_version -ne 3 -or [string]$evidence.source_commit -cne $SourceCommit -or
        [string]$evidence.candidate_image_digest -cne $ImageDigest -or
        [string]$evidence.suite_policy_sha256 -cne $suitePolicyDigest -or
        [string]$evidence.teamengine_version -cne [string]$suitePolicy.teamengine.version -or
        [string]$evidence.teamengine_commit -cne [string]$suitePolicy.teamengine.commit -or
        [string]$evidence.runner_environment_digest -notmatch '^sha256:[0-9a-f]{64}$') {
        throw 'OGC CITE manifest identity binding is invalid'
    }
    $attestation = $evidence.runner_attestation
    Assert-ExactProperties $attestation @(
        'statement_path', 'statement_sha256', 'statement_bytes',
        'signature_path', 'signature_sha256', 'signature_bytes', 'signature_verification',
        'runner_identity_digest', 'verifier_digest', 'trust_root_digest'
    ) 'OGC CITE runner attestation'
    if ([string]$attestation.statement_path -notmatch '^[A-Za-z0-9][A-Za-z0-9._/-]{0,255}\.json$' -or
        [string]$attestation.signature_path -notmatch '^[A-Za-z0-9][A-Za-z0-9._/-]{0,255}$' -or
        [string]$attestation.statement_path -match '(^|/)\.\.(/|$)' -or
        [string]$attestation.signature_path -match '(^|/)\.\.(/|$)' -or
        [IO.Path]::IsPathRooted([string]$attestation.statement_path) -or
        [IO.Path]::IsPathRooted([string]$attestation.signature_path) -or
        [string]$attestation.statement_sha256 -notmatch '^[0-9a-f]{64}$' -or
        [string]$attestation.signature_sha256 -notmatch '^[0-9a-f]{64}$' -or
        [string]$attestation.signature_verification -cne 'verified' -or
        [string]$attestation.runner_identity_digest -notmatch '^sha256:[0-9a-f]{64}$' -or
        [string]$attestation.verifier_digest -notmatch '^sha256:[0-9a-f]{64}$' -or
        [string]$attestation.trust_root_digest -notmatch '^sha256:[0-9a-f]{64}$' -or
        [string]$attestation.runner_identity_digest -ceq [string]$attestation.verifier_digest) {
        throw 'OGC CITE runner attestation binding is invalid'
    }
    [uint64]$statementBytes = Read-NonNegativeInteger (
        [string]$attestation.statement_bytes) 'OGC CITE execution statement bytes'
    [uint64]$signatureBytes = Read-NonNegativeInteger (
        [string]$attestation.signature_bytes) 'OGC CITE runner signature bytes'
    $statementPath = [IO.Path]::GetFullPath((Join-Path $rootPath (
                [string]$attestation.statement_path).Replace('/', [IO.Path]::DirectorySeparatorChar)))
    $signaturePath = [IO.Path]::GetFullPath((Join-Path $rootPath (
                [string]$attestation.signature_path).Replace('/', [IO.Path]::DirectorySeparatorChar)))
    $prefix = $rootPath + [IO.Path]::DirectorySeparatorChar
    if (-not $statementPath.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) -or
        -not $signaturePath.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) -or
        $statementPath -ceq $signaturePath -or
        -not (Test-Path -LiteralPath $statementPath -PathType Leaf) -or
        -not (Test-Path -LiteralPath $signaturePath -PathType Leaf)) {
        throw 'OGC CITE runner attestation files are invalid'
    }
    $statementItem = Get-Item -LiteralPath $statementPath -Force
    $signatureItem = Get-Item -LiteralPath $signaturePath -Force
    if ($null -ne $statementItem.LinkType -or $null -ne $signatureItem.LinkType) {
        throw 'OGC CITE runner attestation files are invalid'
    }
    $statement = Read-BoundEvidenceJson $statementItem.FullName $statementBytes (
        [string]$attestation.statement_sha256)
    Test-BoundOpaqueEvidence $signatureItem.FullName $signatureBytes (
        [string]$attestation.signature_sha256)
    Assert-ExactProperties $statement @(
        'schema_version', 'source_commit', 'candidate_image_digest', 'suite_policy_sha256',
        'teamengine_version',
        'teamengine_commit',
        'runner_environment_digest', 'runner_identity_digest', 'reports'
    ) 'OGC CITE execution statement'
    if ($statement.schema_version -ne 2 -or
        [string]$statement.source_commit -cne $SourceCommit -or
        [string]$statement.candidate_image_digest -cne $ImageDigest -or
        [string]$statement.suite_policy_sha256 -cne $suitePolicyDigest -or
        [string]$statement.suite_policy_sha256 -cne [string]$evidence.suite_policy_sha256 -or
        [string]$statement.teamengine_version -cne [string]$evidence.teamengine_version -or
        [string]$statement.teamengine_commit -cne [string]$evidence.teamengine_commit -or
        [string]$statement.runner_environment_digest -cne [string]$evidence.runner_environment_digest -or
        [string]$statement.runner_identity_digest -cne [string]$attestation.runner_identity_digest) {
        throw 'OGC CITE execution statement identity binding is invalid'
    }
    if (-not $SelfTest) {
        $verifierItem = Get-Item -LiteralPath $RunnerVerifierBinaryPath -Force -ErrorAction Stop
        $trustItem = Get-Item -LiteralPath $RunnerTrustRootPath -Force -ErrorAction Stop
        if ($verifierItem.PSIsContainer -or $null -ne $verifierItem.LinkType -or
            $trustItem.PSIsContainer -or $null -ne $trustItem.LinkType -or
            ('sha256:' + (Get-FileHash -LiteralPath $verifierItem.FullName -Algorithm SHA256).Hash.ToLowerInvariant()) -cne
                [string]$attestation.verifier_digest -or
            ('sha256:' + (Get-FileHash -LiteralPath $trustItem.FullName -Algorithm SHA256).Hash.ToLowerInvariant()) -cne
                [string]$attestation.trust_root_digest) {
            throw 'OGC CITE runner verifier or trust-root binding is invalid'
        }
        $verificationOutput = (& (Join-Path $PSScriptRoot 'verify-ogc-cite-runner-signature.ps1') `
                -StatementPath $statementItem.FullName -SignatureBundlePath $signatureItem.FullName `
                -VerifierBinaryPath $RunnerVerifierBinaryPath `
                -VerificationPolicyPath $RunnerVerificationPolicyPath `
                -TrustRootPath $RunnerTrustRootPath -ExpectedSourceCommit $SourceCommit `
                -ExpectedCandidateImageDigest $ImageDigest `
                -ExpectedRunnerIdentityDigest ([string]$attestation.runner_identity_digest) `
                2>&1 | Out-String)
        if ($LASTEXITCODE -ne 0 -or
            $verificationOutput -notmatch 'OGC_CITE_RUNNER_SIGNATURE_VERIFIED=1' -or
            $verificationOutput -notmatch 'OGC_CITE_RUNNER_SIGNATURE_GATE=PASS') {
            throw 'OGC CITE runner signature did not pass independent cryptographic verification'
        }
    }
    $reports = @($evidence.reports)
    if ($reports.Count -ne $requiredReports.Count) { throw 'OGC CITE report count is invalid' }
    $seen = @{}
    $seenCases = @{}
    foreach ($report in $reports) {
        Assert-ExactProperties $report @(
            'report_id', 'case_id', 'service', 'version', 'suite_id', 'suite_version',
            'suite_commit', 'format',
            'path', 'sha256', 'bytes'
        ) 'OGC CITE report'
        $reportId = [string]$report.report_id
        if (-not $requiredReports.Contains($reportId) -or $seen.ContainsKey($reportId)) {
            throw 'OGC CITE report binding is invalid or duplicated'
        }
        $required = $requiredReports[$reportId]
        $expectedExtension = switch ([string]$report.format) {
            'earl-rdfxml' { '.rdf' }
            'testng-xml' { '.xml' }
            'ctl-xml' { '.xml' }
            default { '' }
        }
        if ([string]$report.case_id -cne $required.case_id -or
            [string]$report.service -cne $required.service -or
            [string]$report.version -cne $required.version -or
            [string]$report.suite_id -cne $required.suite_id -or
            [string]$report.suite_version -cne $required.suite_version -or
            [string]$report.suite_commit -cne $required.suite_commit -or
            [string]$report.format -notin @('testng-xml', 'ctl-xml', 'earl-rdfxml') -or
            [string]$report.path -notmatch '^[A-Za-z0-9][A-Za-z0-9._/-]{0,255}\.(xml|rdf)$' -or
            -not ([string]$report.path).EndsWith($expectedExtension,
                [StringComparison]::Ordinal) -or
            [string]$report.path -match '(^|/)\.\.(/|$)' -or [IO.Path]::IsPathRooted([string]$report.path) -or
            [string]$report.sha256 -notmatch '^[0-9a-f]{64}$') {
            throw 'OGC CITE report metadata is invalid'
        }
        [uint64]$declaredBytes = Read-NonNegativeInteger ([string]$report.bytes) 'OGC CITE report bytes'
        $candidate = [IO.Path]::GetFullPath((Join-Path $rootPath ([string]$report.path).Replace('/', [IO.Path]::DirectorySeparatorChar)))
        $prefix = $rootPath + [IO.Path]::DirectorySeparatorChar
        if (-not $candidate.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
            throw 'OGC CITE report escapes evidence root'
        }
        if (-not (Test-Path -LiteralPath $candidate -PathType Leaf)) { throw 'OGC CITE report is missing' }
        $item = Get-Item -LiteralPath $candidate -Force
        if ($null -ne $item.LinkType) {
            throw 'OGC CITE report content binding is invalid'
        }
        $document = Read-BoundEvidenceXml $item.FullName $declaredBytes ([string]$report.sha256)
        switch ([string]$report.format) {
            'testng-xml' { Test-TestNgResult $document }
            'ctl-xml' { Test-CtlResult $document }
            'earl-rdfxml' { Test-EarlResult $document }
        }
        $seen[$reportId] = $true
        $seenCases[[string]$report.case_id] = $true
    }
    if (@($requiredReports.Keys | Where-Object { -not $seen.ContainsKey($_) }).Count -ne 0 -or
        @($requiredCases | Where-Object { -not $seenCases.ContainsKey($_) }).Count -ne 0) {
        throw 'OGC CITE required report coverage is incomplete'
    }
    $statementReports = @($statement.reports)
    if ($statementReports.Count -ne $reports.Count) {
        throw 'OGC CITE execution statement report count is invalid'
    }
    $reportFields = @(
        'report_id', 'case_id', 'service', 'version', 'suite_id', 'suite_version',
        'suite_commit', 'format',
        'path', 'sha256', 'bytes'
    )
    $statementByReport = @{}
    foreach ($statementReport in $statementReports) {
        Assert-ExactProperties $statementReport $reportFields 'OGC CITE execution statement report'
        $statementReportId = [string]$statementReport.report_id
        if (-not $requiredReports.Contains($statementReportId) -or
            $statementByReport.ContainsKey($statementReportId)) {
            throw 'OGC CITE execution statement report identity is invalid'
        }
        $statementByReport[$statementReportId] = $statementReport
    }
    foreach ($report in $reports) {
        $bound = $statementByReport[[string]$report.report_id]
        foreach ($field in $reportFields) {
            if ([string]$bound.$field -cne [string]$report.$field) {
                throw 'OGC CITE execution statement differs from manifest reports'
            }
        }
    }
    return $reports.Count
}

if ($SelfTest) {
    $temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar)
    $temporaryRoot = Join-Path $temporaryBase ("tastegeo-ogc-cite-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
    $safePattern = '^' + [regex]::Escape($temporaryBase + [IO.Path]::DirectorySeparatorChar + "tastegeo-ogc-cite-$PID-") + '[0-9a-f]{32}$'
    if ([IO.Path]::GetFullPath($temporaryRoot) -notmatch $safePattern) { throw 'OGC CITE self-test root is invalid' }
    [IO.Directory]::CreateDirectory($temporaryRoot) | Out-Null
    try {
        $source = '0123456789abcdef0123456789abcdef01234567'
        $image = 'sha256:' + ('a' * 64)
        $testNgContent = '<testng-results total="3" passed="2" failed="0" skipped="1"><suite/></testng-results>'
        $earlContent = '<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns:cite="http://cite.opengeospatial.org/"><cite:TestRun><cite:testsPassed>2</cite:testsPassed><cite:testsFailed>0</cite:testsFailed><cite:testsSkipped>1</cite:testsSkipped></cite:TestRun></rdf:RDF>'
        $ctlContent = '<execution><log><endtest result="1"/></log><log><endtest result="3"/></log></execution>'
        $reports = @()
        foreach ($reportId in $requiredReports.Keys) {
            $format = if ($reportId -eq 'CITE-002-WFS10') { 'earl-rdfxml' } `
                elseif ($reportId -eq 'CITE-003-WMTS10') { 'ctl-xml' } else { 'testng-xml' }
            $extension = if ($format -eq 'earl-rdfxml') { '.rdf' } else { '.xml' }
            $path = Join-Path $temporaryRoot "$reportId$extension"
            $content = if ($format -eq 'earl-rdfxml') { $earlContent } `
                elseif ($format -eq 'ctl-xml') { $ctlContent } else { $testNgContent }
            [IO.File]::WriteAllText($path, $content, [Text.UTF8Encoding]::new($false))
            $required = $requiredReports[$reportId]
            $reports += [ordered]@{
                report_id = $reportId; case_id = $required.case_id
                service = $required.service; version = $required.version
                suite_id = $required.suite_id; suite_version = $required.suite_version
                suite_commit = $required.suite_commit; format = $format
                path = "$reportId$extension"
                sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
                bytes = (Get-Item -LiteralPath $path).Length
            }
        }
        $manifestFile = Join-Path $temporaryRoot 'manifest.json'
        $statementFile = Join-Path $temporaryRoot 'execution-statement.json'
        $signatureFile = Join-Path $temporaryRoot 'execution-statement.sig'
        [IO.File]::WriteAllText($signatureFile, 'self-test-runner-signature',
            [Text.UTF8Encoding]::new($false))
        $runnerIdentity = 'sha256:' + ('c' * 64)
        $attestation = [ordered]@{
            statement_path = 'execution-statement.json'; statement_sha256 = '0' * 64
            statement_bytes = 0; signature_path = 'execution-statement.sig'
            signature_sha256 = (Get-FileHash -LiteralPath $signatureFile -Algorithm SHA256).Hash.ToLowerInvariant()
            signature_bytes = (Get-Item -LiteralPath $signatureFile).Length
            signature_verification = 'verified'; runner_identity_digest = $runnerIdentity
            verifier_digest = 'sha256:' + ('d' * 64); trust_root_digest = 'sha256:' + ('e' * 64)
        }
        $writeStatement = {
            param($CurrentReports)
            [ordered]@{
                schema_version = 2; source_commit = $source; candidate_image_digest = $image
                suite_policy_sha256 = $suitePolicyDigest
                teamengine_version = [string]$suitePolicy.teamengine.version
                teamengine_commit = [string]$suitePolicy.teamengine.commit
                runner_environment_digest = 'sha256:' + ('b' * 64)
                runner_identity_digest = $runnerIdentity; reports = $CurrentReports
            } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $statementFile -Encoding utf8NoBOM
            $attestation.statement_sha256 = (Get-FileHash -LiteralPath $statementFile -Algorithm SHA256).Hash.ToLowerInvariant()
            $attestation.statement_bytes = (Get-Item -LiteralPath $statementFile).Length
        }
        $writeManifest = {
            param($CurrentReports)
            [ordered]@{
                schema_version = 3; source_commit = $source; candidate_image_digest = $image
                suite_policy_sha256 = $suitePolicyDigest
                teamengine_version = [string]$suitePolicy.teamengine.version
                teamengine_commit = [string]$suitePolicy.teamengine.commit
                runner_environment_digest = 'sha256:' + ('b' * 64)
                runner_attestation = $attestation; reports = $CurrentReports
            } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $manifestFile -Encoding utf8NoBOM
        }
        & $writeStatement $reports
        & $writeManifest $reports
        if ((Test-CiteEvidence $manifestFile $temporaryRoot $source $image) -ne 7) {
            throw 'OGC CITE self-test did not accept valid evidence'
        }
        $oldSchema = Get-Content -LiteralPath $manifestFile -Raw | ConvertFrom-Json -Depth 16
        $oldSchema.schema_version = 2
        $oldSchema | ConvertTo-Json -Depth 16 | Set-Content -LiteralPath $manifestFile -Encoding utf8NoBOM
        $oldSchemaRejected = $false
        try { Test-CiteEvidence $manifestFile $temporaryRoot $source $image | Out-Null } catch {
            $oldSchemaRejected = $true
        }
        if (-not $oldSchemaRejected) { throw 'OGC CITE self-test accepted an obsolete manifest schema' }
        & $writeManifest $reports
        $missingSuiteReports = @($reports | Select-Object -Skip 1)
        & $writeStatement $missingSuiteReports
        & $writeManifest $missingSuiteReports
        $missingSuiteRejected = $false
        try { Test-CiteEvidence $manifestFile $temporaryRoot $source $image | Out-Null } catch {
            $missingSuiteRejected = $true
        }
        if (-not $missingSuiteRejected) { throw 'OGC CITE self-test accepted a missing suite report' }
        & $writeStatement $reports
        & $writeManifest $reports
        $originalSuiteId = $reports[0].suite_id
        $reports[0].suite_id = 'ets-relabelled'
        & $writeManifest $reports
        $relabelRejected = $false
        try { Test-CiteEvidence $manifestFile $temporaryRoot $source $image | Out-Null } catch {
            $relabelRejected = $true
        }
        if (-not $relabelRejected) { throw 'OGC CITE self-test accepted relabelled suite evidence' }
        $reports[0].suite_id = $originalSuiteId
        $originalSuiteVersion = $reports[0].suite_version
        $reports[0].suite_version = '9.9.9'
        & $writeStatement $reports
        & $writeManifest $reports
        $suitePinDriftRejected = $false
        try { Test-CiteEvidence $manifestFile $temporaryRoot $source $image | Out-Null } catch {
            $suitePinDriftRejected = $true
        }
        if (-not $suitePinDriftRejected) { throw 'OGC CITE self-test accepted suite pin drift' }
        $reports[0].suite_version = $originalSuiteVersion
        & $writeStatement $reports
        $reports[0].sha256 = 'f' * 64
        & $writeManifest $reports
        $tamperRejected = $false
        try { Test-CiteEvidence $manifestFile $temporaryRoot $source $image | Out-Null } catch { $tamperRejected = $true }
        if (-not $tamperRejected) { throw 'OGC CITE self-test accepted tampered evidence' }
        $reports[0].sha256 = (Get-FileHash -LiteralPath `
                (Join-Path $temporaryRoot 'CITE-001-WMS11.xml') -Algorithm SHA256).Hash.ToLowerInvariant()
        & $writeStatement $reports
        & $writeManifest $reports
        $spliceRejected = $false
        try { Test-CiteEvidence $manifestFile $temporaryRoot ('f' * 40) $image | Out-Null } catch { $spliceRejected = $true }
        if (-not $spliceRejected) { throw 'OGC CITE self-test accepted cross-commit evidence' }

        $ctlPath = Join-Path $temporaryRoot 'CITE-003-WMTS10.xml'
        [IO.File]::WriteAllText($ctlPath, '<execution><log><endtest result="1"/></log><log><endtest result="4"/></log></execution>', [Text.UTF8Encoding]::new($false))
        $reports[5].sha256 = (Get-FileHash -LiteralPath $ctlPath -Algorithm SHA256).Hash.ToLowerInvariant()
        $reports[5].bytes = (Get-Item -LiteralPath $ctlPath).Length
        & $writeStatement $reports
        & $writeManifest $reports
        $warningRejected = $false
        try { Test-CiteEvidence $manifestFile $temporaryRoot $source $image | Out-Null } catch { $warningRejected = $true }
        if (-not $warningRejected) { throw 'OGC CITE self-test accepted a CTL warning' }

        $xmlPath = Join-Path $temporaryRoot 'CITE-004-WCS10.xml'
        [IO.File]::WriteAllText($xmlPath, '<!DOCTYPE x [<!ENTITY e "unsafe">]><testng-results total="1" passed="1" failed="0" skipped="0"><suite>&e;</suite></testng-results>', [Text.UTF8Encoding]::new($false))
        $reports[6].sha256 = (Get-FileHash -LiteralPath $xmlPath -Algorithm SHA256).Hash.ToLowerInvariant()
        $reports[6].bytes = (Get-Item -LiteralPath $xmlPath).Length
        & $writeStatement $reports
        & $writeManifest $reports
        $dtdRejected = $false
        try { Test-CiteEvidence $manifestFile $temporaryRoot $source $image | Out-Null } catch { $dtdRejected = $true }
        if (-not $dtdRejected) { throw 'OGC CITE self-test accepted a DTD-bearing report' }

        [IO.File]::WriteAllText(
            $manifestFile,
            '{"schema_version":1,"schema_version":1}',
            [Text.UTF8Encoding]::new($false))
        $duplicateKeyRejected = $false
        try { Test-CiteEvidence $manifestFile $temporaryRoot $source $image | Out-Null } catch { $duplicateKeyRejected = $true }
        if (-not $duplicateKeyRejected) { throw 'OGC CITE self-test accepted a duplicate manifest key' }

        [IO.File]::WriteAllBytes($manifestFile, [byte[]](0x7b, 0x22, 0x78, 0x22, 0x3a, 0xff, 0x7d))
        $invalidUtf8Rejected = $false
        try { Test-CiteEvidence $manifestFile $temporaryRoot $source $image | Out-Null } catch { $invalidUtf8Rejected = $true }
        if (-not $invalidUtf8Rejected) { throw 'OGC CITE self-test accepted invalid UTF-8' }
    } finally {
        $resolved = [IO.Path]::GetFullPath($temporaryRoot)
        if ($resolved -match $safePattern -and [IO.Directory]::Exists($resolved)) {
            [IO.Directory]::Delete($resolved, $true)
        }
    }
    Write-Output 'OGC_CITE_SUITE_RELABEL_SELF_TEST=PASS'
    Write-Output 'OGC_CITE_EVIDENCE_SELF_TEST=PASS'
    exit 0
}

if (@($ManifestPath, $EvidenceRoot, $ExpectedSourceCommit, $ExpectedImageDigest,
        $RunnerVerifierBinaryPath, $RunnerVerificationPolicyPath, $RunnerTrustRootPath |
        Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -ne 0) {
    throw 'OGC CITE evidence and pinned runner-verification arguments are required'
}
$count = Test-CiteEvidence ([IO.Path]::GetFullPath($ManifestPath)) ([IO.Path]::GetFullPath($EvidenceRoot)) `
    $ExpectedSourceCommit $ExpectedImageDigest
Write-Output "OGC_CITE_EXTERNAL_REPORT_PASS=$count"
Write-Output "OGC_CITE_EXTERNAL_PASS=$($requiredCases.Count)"
Write-Output 'OGC_CITE_EVIDENCE_GATE=PASS'
