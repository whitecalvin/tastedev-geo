$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$prebuilt = Join-Path $PSScriptRoot 'prepare-exact-v013-ogc-prebuilt-candidate.ps1'
$orchestrator = Join-Path $PSScriptRoot 'invoke-exact-v013-ogc-candidate-set.ps1'
$console = Join-Path $PSScriptRoot 'run-ogc-cite-console.ps1'
$candidateSet = Join-Path $PSScriptRoot 'run-ogc-cite-candidate-set.ps1'
$sfProfileMaterializer = Join-Path $PSScriptRoot 'materialize-ogc-cite-sf-profile.ps1'
foreach ($path in @($prebuilt, $orchestrator, $console, $candidateSet, $sfProfileMaterializer)) {
    $tokens = $null
    $errors = $null
    [void][Management.Automation.Language.Parser]::ParseFile(
        $path, [ref]$tokens, [ref]$errors
    )
    if ($errors.Count -ne 0) { throw "PowerShell parse failed: $path" }
}

$prebuiltText = Get-Content -LiteralPath $prebuilt -Raw -Encoding UTF8
foreach ($required in @(
        "'exact-v0.1.3-ogc-prebuilt-release'",
        "'exact-v0.1.3-ogc-source-bound-prebuilt-execution'",
        "'source-bound candidate build binding does not match the requested binary'",
        "[string]`$item.LinkType -ceq 'HardLink'",
        '(-not [string]::IsNullOrWhiteSpace($SourceBoundBuildBinding))',
        "execution_mode = 'prebuilt-release'",
        'application_rebuilt = $false',
        "[IO.FileMode]::CreateNew",
        "throw 'attempt-local exact candidate copy is not byte-identical'"
    )) {
    if (-not $prebuiltText.Contains($required, [StringComparison]::Ordinal)) {
        throw "prebuilt candidate contract is missing: $required"
    }
}

$orchestratorText = Get-Content -LiteralPath $orchestrator -Raw -Encoding UTF8
foreach ($required in @(
        'exact-v013-ogc-attempt$AttemptNumber-invoked.marker',
        "'prepare-wmts10-cite-attempt-data.ps1'",
        "'tests\fixtures\ogc-cite-sf-postgis-profile'",
        "'-SfProfileDirectory'",
        "'prepare-wfs20-full-applicability-data-dir.ps1'",
        "'prepare-wfs20-cite-runner-harness.ps1'",
        "'prepare-exact-v013-ogc-prebuilt-candidate.ps1'",
        "'test-ogc-cite-authenticated-candidate-preflight.ps1'",
        "'-ApplyLockMigration'",
        "'-Wfs202ExecutionProfile'",
        "'GEOSERVER_SOURCE'",
        "'build\cite\wfs20\citewfs-2.0'",
        'expectedWfs20SourceFileCount = 64',
        "expectedWfs20SourceDigest = '7256164d3b574e08beb54076e327fd6ae997996621a4668952ad0979f44338e0'",
        'focused WFS 2.0 fixture source differs from the pinned contract',
        "'official-wfs20\data_dir'",
        "'official-combined\data_dir'",
        "'-CandidateWfs20DataDirectory'",
        "'-Profile', 'wfs20'",
        "'wfs20-suite-preflight.json'",
        "'-Profile', 'final7'",
        "'combined-suite-preflight.json'",
        "'final-seven-suite-preflight.pass.marker'",
        "'-FullApplicability'",
        "'-PrebuiltCandidate'",
        'SourceBoundBuildBinding',
        'CandidateSourceCommit',
        'ExpectedCandidateSha256',
        'ReusablePrefixDirectory',
        'ExpectedReusableSuiteCount',
        "'-ExpectedReusableSuiteCount', [string]`$ExpectedReusableSuiteCount",
        'EXACT_V013_OGC_REUSED_SUITE_COUNT=$ExpectedReusableSuiteCount',
        'EXACT_V013_OGC_OFFICIAL_SUITE_COUNT=$($fixedSuiteCount - $ExpectedReusableSuiteCount)',
        'EXACT_V013_OGC_OFFICIAL_SUITE_COUNT=7'
    )) {
    if (-not $orchestratorText.Contains($required, [StringComparison]::Ordinal)) {
        throw "exact OGC orchestrator contract is missing: $required"
    }
}

$sfProfile = Join-Path (Split-Path -Parent $PSScriptRoot) `
    'tests\fixtures\ogc-cite-sf-postgis-profile'
$sfProfileSelfTest = (& pwsh -NoProfile -File $sfProfileMaterializer `
        -DataDirectory 'self-test' -ProfileDirectory $sfProfile `
        -EvidencePath 'self-test' -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or $sfProfileSelfTest -notmatch '"profile_file_count": 9' -or
    $sfProfileSelfTest -notmatch '"data_directory_modified": false') {
    throw 'OGC CITE sf profile self-test failed'
}
if ($orchestratorText -match '(?i)retry|Remove-Item|docker\s+(?:rm|volume\s+rm|compose.+down)') {
    throw 'exact OGC orchestrator contains retry or destructive cleanup behavior'
}

$prebuiltSelfTest = (& pwsh -NoProfile -File $prebuilt `
        -AttemptNumber 40 -CandidateBinary 'self-test' `
        -ExpectedCandidateSha256 ('a' * 64) -ExpectedSourceCommit ('b' * 40) `
        -ExpectedQualificationCommit ('c' * 40) -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $prebuiltSelfTest -notmatch 'EXACT_V013_OGC_PREBUILT_CANDIDATE_SELF_TEST=PASS') {
    throw 'prebuilt candidate self-test failed'
}
$orchestratorSelfTest = (& pwsh -NoProfile -File $orchestrator `
        -AttemptNumber 40 -ExpectedQualificationCommit ('a' * 40) -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or $orchestratorSelfTest -notmatch '"fixed_suite_count": 7' -or
    $orchestratorSelfTest -notmatch '"application_build_invocations": 0') {
    throw 'exact OGC orchestrator self-test failed'
}

Write-Output 'EXACT_V013_OGC_PREBUILT_CONTRACT=PASS'
Write-Output 'EXACT_V013_OGC_ORCHESTRATOR_CONTRACT=PASS'
Write-Output 'EXACT_V013_OGC_SF_PROFILE_CONTRACT=PASS'
