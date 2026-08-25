param(
    [Parameter(Mandatory = $true)] [string]$StatementPath,
    [Parameter(Mandatory = $true)] [string]$ExpectedSha256,
    [string]$PolicyRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'
$zero40 = '0' * 40
$zero64 = '0' * 64

function Assert-ExactProperties(
    [System.Text.Json.JsonElement]$Element,
    [string[]]$Expected,
    [string]$Context
) {
    if ($Element.ValueKind -ne [System.Text.Json.JsonValueKind]::Object) {
        throw "$Context must be a JSON object"
    }
    $actual = @($Element.EnumerateObject() | ForEach-Object Name)
    if ($actual.Count -ne $Expected.Count) { throw "$Context property count is invalid" }
    foreach ($name in $Expected) {
        if ($actual -cnotcontains $name) { throw "$Context is missing property: $name" }
    }
}

function Assert-NoDuplicateProperties(
    [System.Text.Json.JsonElement]$Element,
    [string]$Context
) {
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $seen.Add($property.Name)) { throw "$Context contains a duplicate property" }
            Assert-NoDuplicateProperties $property.Value "$Context.$($property.Name)"
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        $index = 0
        foreach ($item in $Element.EnumerateArray()) {
            Assert-NoDuplicateProperties $item "$Context[$index]"
            $index++
        }
    }
}

function Get-RequiredString(
    [System.Text.Json.JsonElement]$Element,
    [string]$Name,
    [string]$Pattern,
    [string]$Context
) {
    $property = $Element.GetProperty($Name)
    if ($property.ValueKind -ne [System.Text.Json.JsonValueKind]::String) {
        throw "$Context.$Name must be a string"
    }
    $value = $property.GetString()
    if ($value -cnotmatch $Pattern) { throw "$Context.$Name has an invalid value" }
    return $value
}

if ($ExpectedSha256 -cnotmatch '^[0-9a-f]{64}$') {
    throw 'ExpectedSha256 must be a lowercase SHA-256 value without a prefix'
}
$statement = Get-Item -LiteralPath $StatementPath -Force
if ($statement.PSIsContainer -or
    ($statement.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
    $statement.Length -lt 2 -or $statement.Length -gt 1MB) {
    throw 'The runner statement must be a bounded regular file'
}
$actualSha256 = (Get-FileHash -LiteralPath $statement.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actualSha256 -cne $ExpectedSha256) {
    throw 'The runner statement digest does not match the approved digest'
}

$bytes = [IO.File]::ReadAllBytes($statement.FullName)
if ($bytes.Length -ge 3 -and $bytes[0] -eq 0xef -and $bytes[1] -eq 0xbb -and $bytes[2] -eq 0xbf) {
    throw 'The runner statement must be UTF-8 without a byte-order mark'
}
$json = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
$document = [System.Text.Json.JsonDocument]::Parse($json)
try {
    $root = $document.RootElement
    Assert-NoDuplicateProperties $root 'statement'
    Assert-ExactProperties $root @(
        'schema_version', 'source_commit', 'candidate_image_digest', 'suite_policy_sha256',
        'teamengine_version', 'teamengine_commit', 'runner_environment_digest',
        'runner_identity_digest', 'reports'
    ) 'statement'
    if ($root.GetProperty('schema_version').GetInt32() -ne 2) {
        throw 'The runner statement schema version is invalid'
    }

    $sourceCommit = Get-RequiredString $root 'source_commit' '^[0-9a-f]{40}$' 'statement'
    $candidateDigest = Get-RequiredString $root 'candidate_image_digest' '^sha256:[0-9a-f]{64}$' 'statement'
    $environmentDigest = Get-RequiredString $root 'runner_environment_digest' '^sha256:[0-9a-f]{64}$' 'statement'
    $identityDigest = Get-RequiredString $root 'runner_identity_digest' '^sha256:[0-9a-f]{64}$' 'statement'
    if ($sourceCommit -ceq $zero40 -or $candidateDigest -ceq "sha256:$zero64" -or
        $environmentDigest -ceq "sha256:$zero64" -or $identityDigest -ceq "sha256:$zero64") {
        throw 'The runner statement retains a HOLD placeholder'
    }

    $policyPath = Join-Path $PolicyRoot 'docs\ogc-cite-suite-policy.json'
    $policyItem = Get-Item -LiteralPath $policyPath -Force
    if (($policyItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'The OGC CITE suite policy must be a regular repository file'
    }
    $policy = Get-Content -LiteralPath $policyItem.FullName -Raw -Encoding UTF8 |
        ConvertFrom-Json -Depth 16
    $policySha256 = 'sha256:' + (Get-FileHash -LiteralPath $policyItem.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    if ((Get-RequiredString $root 'suite_policy_sha256' '^sha256:[0-9a-f]{64}$' 'statement') -cne $policySha256 -or
        (Get-RequiredString $root 'teamengine_version' '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$' 'statement') -cne [string]$policy.teamengine.version -or
        (Get-RequiredString $root 'teamengine_commit' '^[0-9a-f]{40}$' 'statement') -cne [string]$policy.teamengine.commit) {
        throw 'The runner statement does not bind the trusted CITE suite policy'
    }

    $expectedReports = @{}
    foreach ($report in @($policy.reports)) { $expectedReports[[string]$report.report_id] = $report }
    $reports = $root.GetProperty('reports')
    if ($reports.ValueKind -ne [System.Text.Json.JsonValueKind]::Array -or
        $reports.GetArrayLength() -ne 7 -or $expectedReports.Count -ne 7) {
        throw 'The runner statement must bind all seven official CITE reports'
    }
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($report in $reports.EnumerateArray()) {
        Assert-ExactProperties $report @(
            'report_id', 'case_id', 'service', 'version', 'suite_id', 'suite_version',
            'suite_commit', 'format', 'path', 'sha256', 'bytes'
        ) 'statement.report'
        $reportId = Get-RequiredString $report 'report_id' '^CITE-[0-9]{3}-[A-Z0-9]+$' 'statement.report'
        if (-not $seen.Add($reportId) -or -not $expectedReports.ContainsKey($reportId)) {
            throw 'The runner statement contains an unknown or duplicate CITE report'
        }
        $expected = $expectedReports[$reportId]
        if ((Get-RequiredString $report 'case_id' '^CITE-[0-9]{3}$' 'statement.report') -cne [string]$expected.case_id -or
            (Get-RequiredString $report 'service' '^(WMS|WFS|WMTS|WCS)$' 'statement.report') -cne [string]$expected.service -or
            (Get-RequiredString $report 'version' '^[0-9]+\.[0-9]+\.[0-9]+$' 'statement.report') -cne [string]$expected.protocol_version -or
            (Get-RequiredString $report 'suite_id' '^ets-[a-z0-9]+$' 'statement.report') -cne [string]$expected.suite_id -or
            (Get-RequiredString $report 'suite_version' '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$' 'statement.report') -cne [string]$expected.suite_version -or
            (Get-RequiredString $report 'suite_commit' '^[0-9a-f]{40}$' 'statement.report') -cne [string]$expected.suite_commit) {
            throw 'The runner statement CITE report mapping is invalid'
        }
        $path = Get-RequiredString $report 'path' '^[A-Za-z0-9][A-Za-z0-9._/-]{0,255}$' 'statement.report'
        $digest = Get-RequiredString $report 'sha256' '^[0-9a-f]{64}$' 'statement.report'
        [void](Get-RequiredString $report 'format' '^(testng-xml|ctl-xml|earl-rdfxml)$' 'statement.report')
        $length = $report.GetProperty('bytes')
        $lengthValue = 0L
        if ($path.Contains('..', [StringComparison]::Ordinal) -or [IO.Path]::IsPathRooted($path) -or
            $digest -ceq $zero64 -or $length.ValueKind -ne [System.Text.Json.JsonValueKind]::Number -or
            -not $length.TryGetInt64([ref]$lengthValue) -or $lengthValue -lt 1 -or $lengthValue -gt 100MB) {
            throw 'The runner statement CITE report artifact binding is invalid'
        }
    }
} finally {
    $document.Dispose()
}

Write-Output 'OGC_CITE_SIGNING_INPUT_GATE=PASS'
