$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$rust = Split-Path -Parent $PSScriptRoot
$policyPath = Join-Path $rust 'docs\ogc-cite-console-execution-policy.json'
$runnerPath = Join-Path $PSScriptRoot 'run-ogc-cite-console.ps1'
$ownedEnvironmentPath = Join-Path $PSScriptRoot 'owned-candidate-environment.ps1'
$evidenceTemplatePath = Join-Path $rust 'docs\ogc-cite-evidence.template.json'
$statementTemplatePath = Join-Path $rust 'docs\ogc-cite-execution-statement.template.json'
$verifierPath = Join-Path $PSScriptRoot 'test-ogc-cite-evidence.ps1'

if (-not (Test-Path -LiteralPath $policyPath -PathType Leaf)) {
    throw 'OGC CITE console execution policy is missing'
}
if (-not (Test-Path -LiteralPath $runnerPath -PathType Leaf)) {
    throw 'OGC CITE console runner is missing'
}
foreach ($path in @(
        $ownedEnvironmentPath, $evidenceTemplatePath, $statementTemplatePath, $verifierPath
    )) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw 'OGC CITE console release contract input is missing'
    }
}

$policy = Get-Content -LiteralPath $policyPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16
$expected = @(
    'ets-wms11', 'ets-wms13', 'ets-wfs10', 'ets-wfs11',
    'ets-wfs20', 'ets-wmts10', 'ets-wcs10'
)
$actual = @($policy.suites | ForEach-Object { [string]$_.suite_id })
if (@($policy.suites).Count -ne 7 -or
    @(Compare-Object -ReferenceObject $expected -DifferenceObject $actual).Count -ne 0) {
    throw 'OGC CITE console suite set is incomplete'
}
if ([int]$policy.schema_version -ne 1 -or
    [string]$policy.teamengine_version -cne '6.0.0' -or
    [int]$policy.timeout_seconds -lt 60 -or
    [long]$policy.maximum_report_bytes -gt 67108864 -or
    [long]$policy.maximum_log_bytes -gt 8388608) {
    throw 'OGC CITE console bounds are invalid'
}

foreach ($suite in $policy.suites) {
    if (-not [bool]$suite.read_only -or
        [string]::IsNullOrWhiteSpace([string]$suite.source) -or
        [string]::IsNullOrWhiteSpace([string]$suite.suite_name) -or
        [string]::IsNullOrWhiteSpace([string]$suite.capabilities_path) -or
        [string]::IsNullOrWhiteSpace([string]$suite.service) -or
        [string]::IsNullOrWhiteSpace([string]$suite.version)) {
        throw "OGC CITE console contract is invalid: $($suite.suite_id)"
    }
    $isWcsPackageDirectory = [string]$suite.suite_id -ceq 'ets-wcs10' -and
        [string]$suite.source -ceq 'wcs/1.0.0/ctl'
    if (([string]$suite.source -notmatch '\.(xml|ctl)$' -and -not $isWcsPackageDirectory) -or
        [string]$suite.source -match '(^|/)main\.(xml|ctl)$') {
        throw "OGC CITE console source must avoid interactive duplicate definitions: $($suite.suite_id)"
    }
    $mode = [string]$suite.input_mode
    if ($mode -notin @('parameters', 'form')) {
        throw "OGC CITE console input mode is invalid: $($suite.suite_id)"
    }
    if ($mode -eq 'parameters' -and
        [string]::IsNullOrWhiteSpace([string]$suite.target_key)) {
        throw "OGC CITE console parameter key is missing: $($suite.suite_id)"
    }
    if ($mode -eq 'form' -and
        [string]::IsNullOrWhiteSpace([string]$suite.target_key)) {
        throw "OGC CITE console form key is missing: $($suite.suite_id)"
    }
}

$runner = Get-Content -LiteralPath $runnerPath -Raw -Encoding UTF8
foreach ($required in @(
        "Join-Path `$PSScriptRoot 'owned-candidate-environment.ps1'",
        '. $ownedEnvironmentPath',
        'teamengine-console-6.0.0-bin.zip',
        'teamengine-console-6.0.0-base.zip',
        'teamengine-common-libs.zip',
        'teamengine_common_libs_sha256',
        'com.occamlab.te.Test',
        'com.occamlab.te.ViewLog',
        'ConvertTo-SafeText',
        'Get-CtlCounts',
        'Get-EarlCounts',
        'Get-CiteExecutionVerdict',
        'Write-MaterializedReportLogs',
        'users\ogctest',
        'xml:base',
        'GetRelativePath($sessionRoot',
        'earl-results.rdf',
        'target_url_materialized = $false',
        '[string]$CandidateBaseUri',
        'candidate base URI must be an absolute loopback HTTP endpoint',
        "`$candidateExecutionMode = if (`$Target -eq 'reference') { 'reference' } elseif (`$externalCandidate)",
        'candidate_execution_mode = $candidateExecutionMode',
        'release_eligible = $false',
        'OGC_CITE_CONSOLE_ARCHIVE_REJECTION_SELF_TEST=PASS',
        'OGC_CITE_CONSOLE_APPLICABLE_SKIP_SELF_TEST=PASS',
        'OGC_CITE_CONSOLE_SANITIZATION_SELF_TEST=PASS'
        'OGC_CITE_CONSOLE_EXPLICIT_ENV_PRECEDENCE_SELF_TEST=PASS',
        'OGC_CITE_CONSOLE_EXTERNAL_CANDIDATE_SELF_TEST=PASS'
    )) {
    if (-not $runner.Contains($required, [StringComparison]::Ordinal)) {
        throw "OGC CITE console runner invariant is missing: $required"
    }
}
if ($runner -match 'Invoke-Expression|Start-Process|cmd\.exe|test\.bat|Expand-Archive') {
    throw 'OGC CITE console runner uses an unapproved shell or archive path'
}

. $ownedEnvironmentPath
$probe = [Diagnostics.ProcessStartInfo]::new()
$probe.Environment['GEOSERVER_RS_POLICY_PROBE'] = 'remove-me'
$probe.Environment['TASTEGEO_POLICY_PROBE'] = 'preserve-me'
Reset-OwnedCandidateEnvironment $probe
if ($probe.Environment.ContainsKey('GEOSERVER_RS_POLICY_PROBE') -or
    [string]$probe.Environment['TASTEGEO_POLICY_PROBE'] -cne 'preserve-me') {
    throw 'owned candidate environment reset is not prefix-confined'
}

foreach ($templatePath in @($evidenceTemplatePath, $statementTemplatePath)) {
    $template = Get-Content -LiteralPath $templatePath -Raw -Encoding UTF8 |
        ConvertFrom-Json -Depth 16
    $reports = @($template.reports)
    if ($reports.Count -ne 7 -or @($reports | Where-Object {
                [string]$_.format -cne 'earl-rdfxml' -or
                [string]$_.path -notmatch '\.rdf$'
            }).Count -ne 0) {
        throw 'OGC CITE console release template format is stale'
    }
}
$verifier = Get-Content -LiteralPath $verifierPath -Raw -Encoding UTF8
if (-not $verifier.Contains("'earl-rdfxml' { '.rdf' }", [StringComparison]::Ordinal)) {
    throw 'OGC CITE verifier does not bind EARL to the RDF extension'
}

$runnerSelfTest = (& $runnerPath -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $runnerSelfTest -notmatch 'OGC_CITE_CONSOLE_RUNNER_SELF_TEST=PASS' -or
    $runnerSelfTest -notmatch 'OGC_CITE_CONSOLE_ARCHIVE_REJECTION_SELF_TEST=PASS' -or
    $runnerSelfTest -notmatch 'OGC_CITE_CONSOLE_APPLICABLE_SKIP_SELF_TEST=PASS' -or
    $runnerSelfTest -notmatch 'OGC_CITE_CONSOLE_SANITIZATION_SELF_TEST=PASS' -or
    $runnerSelfTest -notmatch 'OGC_CITE_CONSOLE_EXPLICIT_ENV_PRECEDENCE_SELF_TEST=PASS' -or
    $runnerSelfTest -notmatch 'OGC_CITE_CONSOLE_EXTERNAL_CANDIDATE_SELF_TEST=PASS') {
    throw 'OGC CITE console runner self-test failed'
}

Write-Output 'OGC_CITE_CONSOLE_EXECUTION_POLICY=PASS'
