param(
    [string]$CandidateSetDirectory,
    [string]$OutputDirectory,
    [ValidatePattern('^[0-9a-f]{40}$')] [string]$ExpectedCandidateSourceCommit,
    [ValidatePattern('^[0-9a-f]{40}$')] [string]$ExpectedRunnerSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')] [string]$ExpectedCandidateImageDigest,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$rust = Split-Path -Parent $PSScriptRoot
$suitePolicyPath = Join-Path $rust 'docs\ogc-cite-suite-policy.json'
$suiteMap = [ordered]@{
    'ets-wms11' = [ordered]@{ report_id='CITE-001-WMS11'; case_id='CITE-001'; service='WMS'; version='1.1.1'; total=88; passed=88; skipped=0 }
    'ets-wms13' = [ordered]@{ report_id='CITE-001-WMS13'; case_id='CITE-001'; service='WMS'; version='1.3.0'; total=222; passed=222; skipped=0 }
    'ets-wfs10' = [ordered]@{ report_id='CITE-002-WFS10'; case_id='CITE-002'; service='WFS'; version='1.0.0'; total=290; passed=290; skipped=0 }
    'ets-wfs11' = [ordered]@{ report_id='CITE-002-WFS11'; case_id='CITE-002'; service='WFS'; version='1.1.0'; total=99; passed=99; skipped=0 }
    'ets-wfs20' = [ordered]@{ report_id='CITE-002-WFS20'; case_id='CITE-002'; service='WFS'; version='2.0.0'; total=812; passed=290; skipped=522 }
    'ets-wmts10' = [ordered]@{ report_id='CITE-003-WMTS10'; case_id='CITE-003'; service='WMTS'; version='1.0.0'; total=62; passed=45; skipped=17 }
    'ets-wcs10' = [ordered]@{ report_id='CITE-004-WCS10'; case_id='CITE-004'; service='WCS'; version='1.0.0'; total=80; passed=80; skipped=0 }
}

function Get-Snapshot([string]$Path, [long]$MaximumBytes, [string]$Label) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or
        $item.Length -gt $MaximumBytes) { throw "$Label is not a bounded regular file" }
    [pscustomobject]@{
        Path=$item.FullName; Bytes=[long]$item.Length
        Digest='sha256:'+(Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Write-NewJson([string]$Path, $Value) {
    if (Test-Path -LiteralPath $Path) { throw 'signing-request file already exists' }
    $json=(ConvertTo-Json -InputObject $Value -Depth 16) -replace "`r",''
    [IO.File]::WriteAllText($Path,$json+"`n",[Text.UTF8Encoding]::new($false))
}

function Get-Sha256Text([string]$Text) {
    $bytes=[Text.Encoding]::UTF8.GetBytes($Text)
    try { 'sha256:'+[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant() }
    finally { [Array]::Clear($bytes,0,$bytes.Length) }
}

function Assert-RelativeChild([string]$Root, [string]$Relative, [string]$Label) {
    if ($Relative -notmatch '^[A-Za-z0-9][A-Za-z0-9._/-]{0,255}$' -or
        $Relative -match '(^|/)\.\.(/|$)' -or [IO.Path]::IsPathRooted($Relative)) {
        throw "$Label path is invalid"
    }
    $rootPath=[IO.Path]::GetFullPath($Root).TrimEnd([IO.Path]::DirectorySeparatorChar)
    $path=[IO.Path]::GetFullPath((Join-Path $rootPath $Relative.Replace('/',[IO.Path]::DirectorySeparatorChar)))
    if (-not $path.StartsWith($rootPath+[IO.Path]::DirectorySeparatorChar,
            [StringComparison]::OrdinalIgnoreCase)) { throw "$Label escaped its root" }
    $path
}

function Write-SigningRequest(
    [string]$CandidateRoot, [string]$OutputRoot,
    [string]$CandidateSource, [string]$RunnerSource, [string]$ImageDigest
) {
    $candidate=[IO.Path]::GetFullPath($CandidateRoot)
    $output=[IO.Path]::GetFullPath($OutputRoot)
    if (Test-Path -LiteralPath $output) { throw 'signing-request output already exists' }
    $manifestSnapshot=Get-Snapshot (Join-Path $candidate 'candidate-set-manifest.json') 1MB 'candidate-set manifest'
    $manifest=Get-Content -Raw -LiteralPath $manifestSnapshot.Path -Encoding UTF8|ConvertFrom-Json -Depth 32
    $suiteIds=@($manifest.suite_ids)
    if ([int]$manifest.schema_version -ne 2 -or [string]$manifest.status -cne 'pass' -or
        [bool]$manifest.release_eligible -or [string]$manifest.source_commit -cne $CandidateSource -or
        [string]$manifest.runner_source_commit -cne $RunnerSource -or
        [string]$manifest.candidate_execution_mode -cne 'external-loopback' -or
        [string]$manifest.candidate_image_digest -cne $ImageDigest -or
        [string]$manifest.candidate_runtime_image_digest -notmatch '^sha256:[0-9a-f]{64}$' -or
        [string]$manifest.runtime_archive_digest -notmatch '^sha256:[0-9a-f]{64}$' -or
        [int]$manifest.required_suite_count -ne 7 -or [int]$manifest.completed_suite_count -ne 7 -or
        @(Compare-Object $suiteIds @($suiteMap.Keys) -SyncWindow 0).Count -ne 0 -or
        [bool]$manifest.environment_file_materialized) { throw 'candidate-set manifest is not signing eligible' }

    $policySnapshot=Get-Snapshot $suitePolicyPath 1MB 'suite policy'
    $policy=Get-Content -Raw -LiteralPath $policySnapshot.Path -Encoding UTF8|ConvertFrom-Json -Depth 16
    if ([int]$policy.schema_version -ne 1 -or @($policy.reports).Count -ne 7) {
        throw 'suite policy is invalid'
    }
    $staging=$output+'.staging-'+[guid]::NewGuid().ToString('N')
    [IO.Directory]::CreateDirectory((Join-Path $staging 'reports'))|Out-Null
    try {
        $reports=[Collections.Generic.List[object]]::new()
        $executionBindings=[Collections.Generic.List[object]]::new()
        foreach($suiteId in $suiteMap.Keys) {
            $mapping=$suiteMap[$suiteId]
            $record=@($manifest.reports|Where-Object{[string]$_.suite_id -ceq $suiteId})
            $pin=@($policy.reports|Where-Object{[string]$_.suite_id -ceq $suiteId})
            if ($record.Count -ne 1 -or $pin.Count -ne 1) { throw 'suite evidence mapping is ambiguous' }
            $executionPath=Assert-RelativeChild $candidate ([string]$record[0].execution_manifest_path) 'execution manifest'
            $reportPath=Assert-RelativeChild $candidate ([string]$record[0].report_path) 'suite report'
            $execution=Get-Snapshot $executionPath 1MB 'execution manifest'
            $report=Get-Snapshot $reportPath 32MB 'suite report'
            $executionDocument=Get-Content -Raw -LiteralPath $execution.Path -Encoding UTF8|ConvertFrom-Json -Depth 16
            if ($execution.Digest -cne [string]$record[0].execution_manifest_sha256 -or
                $execution.Bytes -ne [long]$record[0].execution_manifest_bytes -or
                $report.Digest -cne [string]$record[0].report_sha256 -or
                $report.Bytes -ne [long]$record[0].report_bytes -or
                [string]$executionDocument.suite_id -cne $suiteId -or
                [string]$executionDocument.report_id -cne [string]$mapping.report_id -or
                [string]$executionDocument.suite_version -cne [string]$pin[0].suite_version -or
                [string]$executionDocument.suite_commit -cne [string]$pin[0].suite_commit -or
                [string]$executionDocument.verdict -cne 'pass' -or -not [bool]$executionDocument.official_suite_passed -or
                [int]$executionDocument.total -ne [int]$mapping.total -or
                [int]$executionDocument.passed -ne [int]$mapping.passed -or
                [int]$executionDocument.skipped -ne [int]$mapping.skipped -or
                [int]$executionDocument.failed -ne 0 -or [int]$executionDocument.inherited_failure -ne 0 -or
                [int]$executionDocument.not_tested -ne 0 -or [int]$executionDocument.warning -ne 0) {
                throw 'suite execution binding is invalid'
            }
            $destination="reports/$($mapping.report_id).rdf"
            Copy-Item -LiteralPath $report.Path -Destination (Join-Path $staging $destination) -ErrorAction Stop
            $reports.Add([ordered]@{
                report_id=$mapping.report_id;case_id=$mapping.case_id;service=$mapping.service
                version=$mapping.version;suite_id=$suiteId;suite_version=[string]$pin[0].suite_version
                suite_commit=[string]$pin[0].suite_commit;format='earl-rdfxml';path=$destination
                sha256=$report.Digest.Substring(7);bytes=$report.Bytes
            })
            $executionBindings.Add([ordered]@{suite_id=$suiteId;sha256=$execution.Digest;bytes=$execution.Bytes})
        }
        $environment=[ordered]@{
            schema_version=1;runner_source_commit=$RunnerSource
            candidate_runtime_identity_digest=[string]$manifest.candidate_runtime_identity_digest
            candidate_runtime_image_digest=[string]$manifest.candidate_runtime_image_digest
            runtime_archive_digest=[string]$manifest.runtime_archive_digest
            source_preparation_manifest_sha256=[string]$manifest.source_preparation_manifest_sha256
            console_execution_policy_sha256=[string]$manifest.console_execution_policy_sha256
            suite_policy_sha256=$policySnapshot.Digest;execution_manifests=@($executionBindings)
        }
        $environmentCompact=($environment|ConvertTo-Json -Depth 12 -Compress)-replace "`r",''
        $environmentDigest=Get-Sha256Text $environmentCompact
        $identityCompact=([ordered]@{runner_source_commit=$RunnerSource;runner_environment_digest=$environmentDigest}|ConvertTo-Json -Compress)-replace "`r",''
        $runnerIdentity=Get-Sha256Text $identityCompact
        $statement=[ordered]@{
            schema_version=2;source_commit=$CandidateSource;candidate_image_digest=$ImageDigest
            suite_policy_sha256=$policySnapshot.Digest;teamengine_version=[string]$policy.teamengine.version
            teamengine_commit=[string]$policy.teamengine.commit;runner_environment_digest=$environmentDigest
            runner_identity_digest=$runnerIdentity;reports=@($reports)
        }
        Write-NewJson (Join-Path $staging 'runner-environment.json') $environment
        Write-NewJson (Join-Path $staging 'execution-statement.json') $statement
        $statementSnapshot=Get-Snapshot (Join-Path $staging 'execution-statement.json') 1MB 'execution statement'
        Write-NewJson (Join-Path $staging 'signing-request.json') ([ordered]@{
            schema_version=1;status='awaiting_signature';release_eligible=$false
            source_commit=$CandidateSource;runner_source_commit=$RunnerSource
            candidate_image_digest=$ImageDigest;candidate_runtime_image_digest=[string]$manifest.candidate_runtime_image_digest
            runtime_archive_digest=[string]$manifest.runtime_archive_digest
            statement_path='execution-statement.json';statement_sha256=$statementSnapshot.Digest
            statement_bytes=$statementSnapshot.Bytes;runner_identity_digest=$runnerIdentity
            runner_environment_digest=$environmentDigest;report_count=7;signature_required=$true
        })
        [IO.Directory]::Move($staging,$output)
        $staging=$null
        Write-Output 'OGC_CITE_RUNNER_SIGNING_REQUEST_REPORT_COUNT=7'
        Write-Output 'OGC_CITE_RUNNER_SIGNING_REQUEST_GATE=PASS'
    } finally { if ($staging -and (Test-Path -LiteralPath $staging)) { Remove-Item -LiteralPath $staging -Recurse -Force } }
}

if ($SelfTest) {
    $temporary=Join-Path ([IO.Path]::GetTempPath()) (
        'tastegeo-ogc-signing-request-'+$PID+'-'+[guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporary)|Out-Null
    try {
        $path=Join-Path $temporary 'create-new.json'
        Write-NewJson $path ([ordered]@{status='awaiting_signature';release_eligible=$false})
        $snapshot=Get-Snapshot $path 1MB 'self-test signing request'
        if ($snapshot.Digest -notmatch '^sha256:[0-9a-f]{64}$') {
            throw 'signing-request digest self-test failed'
        }
        $overwriteRejected=$false
        try { Write-NewJson $path ([ordered]@{status='mutated'}) } catch { $overwriteRejected=$true }
        if (-not $overwriteRejected) { throw 'signing-request self-test accepted overwrite' }
        $escapeRejected=$false
        try { Assert-RelativeChild $temporary '../escape.json' 'self-test'|Out-Null } catch {
            $escapeRejected=$true
        }
        if (-not $escapeRejected) { throw 'signing-request self-test accepted path escape' }
    } finally { if (Test-Path -LiteralPath $temporary) { Remove-Item -LiteralPath $temporary -Recurse -Force } }
    Write-Output 'OGC_CITE_RUNNER_SIGNING_REQUEST_CREATE_NEW_SELF_TEST=PASS'
    Write-Output 'OGC_CITE_RUNNER_SIGNING_REQUEST_PATH_SELF_TEST=PASS'
    Write-Output 'OGC_CITE_RUNNER_SIGNING_REQUEST_SELF_TEST=PASS'
    exit 0
}
foreach($value in @($CandidateSetDirectory,$OutputDirectory,$ExpectedCandidateSourceCommit,
        $ExpectedRunnerSourceCommit,$ExpectedCandidateImageDigest)) {
    if ([string]::IsNullOrWhiteSpace($value)) { throw 'signing-request arguments are incomplete' }
}
Write-SigningRequest $CandidateSetDirectory $OutputDirectory $ExpectedCandidateSourceCommit `
    $ExpectedRunnerSourceCommit $ExpectedCandidateImageDigest
