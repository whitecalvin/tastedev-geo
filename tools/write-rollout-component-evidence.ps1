param(
    [ValidatePattern('^[0-9a-f]{40}$')][string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')][string]$CandidateImageDigest,
    [string]$ProductionRolloutInputPath,
    [string]$OutputDirectory,
    [switch]$SelfTest
)
$ErrorActionPreference='Stop';$rust=Split-Path -Parent $PSScriptRoot;$checksRequired=@('shadow','canary','automatic-rollback','state-integrity')
function Snapshot([string]$Path){$item=Get-Item $Path -Force -ErrorAction Stop;if($item.PSIsContainer-or$null-ne$item.LinkType-or$item.Length-le0-or$item.Length-gt1MB){throw 'rollout input/report is not a bounded regular file'};[pscustomobject]@{Path=$item.FullName;Bytes=[long]$item.Length;Digest='sha256:'+(Get-FileHash $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}}
function Unchanged($Snapshot){$now=Snapshot $Snapshot.Path;if($now.Bytes-ne$Snapshot.Bytes-or$now.Digest-cne$Snapshot.Digest){throw 'rollout evidence changed during assembly'}}
function Json($Value,[string]$Path){$text=(($Value|ConvertTo-Json -Depth 20)-replace"`r",'')+"`n";[IO.File]::WriteAllText($Path,$text,[Text.UTF8Encoding]::new($false))}
function RolloutGate([string]$InputPath,[string]$OutputPath){$text=(& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-compat-tests --bin production-rollout-gate -- --input $InputPath --output $OutputPath 2>&1|Out-String);$exitCode=$LASTEXITCODE;$outputExists=Test-Path $OutputPath -PathType Leaf;if($exitCode-ne0-or-not$outputExists){if($SelfTest){throw "production rollout evidence did not pass (exit=$exitCode, output=$outputExists): $text"};throw "production rollout evidence did not pass (exit=$exitCode, output=$outputExists)"};Get-Content $OutputPath -Raw|ConvertFrom-Json -Depth 16}
function ValidateReport($Report,[string]$Source,[string]$Image){$expected=@('schema_version','decision','reason','source_revision','candidate_image_digest','previous_image_digest','deployment_environment_digest','traffic_policy_digest','state_digest','shadow_sample_count','canary_sample_count','post_rollback_read_count','rollback_milliseconds')|Sort-Object;$actual=@($Report.PSObject.Properties.Name|Sort-Object);if(@(Compare-Object $actual $expected -SyncWindow 0).Count-ne0-or[int]$Report.schema_version-ne1-or[string]$Report.decision-cne'pass'-or[string]$Report.reason-cne'production-rollout-passed'-or[string]$Report.source_revision-cne$Source-or[string]$Report.candidate_image_digest-cne$Image){throw 'production rollout PASS report is invalid'};foreach($field in @('candidate_image_digest','previous_image_digest','deployment_environment_digest','traffic_policy_digest','state_digest')){if([string]$Report.$field-cnotmatch'^sha256:[0-9a-f]{64}$'){throw 'production rollout digest is invalid'}};if([string]$Report.previous_image_digest-ceq$Image-or[uint64]$Report.shadow_sample_count-eq0-or[uint64]$Report.canary_sample_count-eq0-or[uint64]$Report.post_rollback_read_count-eq0){throw 'production rollout cardinality is invalid'}}
function OutputSet(
    [string]$Directory,
    [string]$Source,
    [string]$Image,
    [string]$InputDigest,
    [string]$ReportDigest,
    $Report,
    $TypedInput
){
    if(Test-Path $Directory){throw 'rollout component output exists'}
    if([int]$TypedInput.schema_version-ne1-or
        [string]$TypedInput.evidence.source_revision-cne$Source-or
        [string]$TypedInput.evidence.candidate_image_digest-cne$Image){
        throw 'rollout typed input identity is invalid'
    }
    [IO.Directory]::CreateDirectory($Directory)|Out-Null
    $artifacts=Join-Path $Directory 'artifacts'
    [IO.Directory]::CreateDirectory($artifacts)|Out-Null
    $common=[ordered]@{
        schema_version=1;decision='pass';source_revision=$Source;candidate_image_digest=$Image
        previous_image_digest=[string]$Report.previous_image_digest
        deployment_environment_digest=[string]$Report.deployment_environment_digest
        traffic_policy_digest=[string]$Report.traffic_policy_digest
        input_digest=$InputDigest;report_digest=$ReportDigest
    }
    $specific=[ordered]@{
        'shadow'=[ordered]@{
            minimum_shadow_samples=[uint64]$TypedInput.policy.minimum_shadow_samples
            maximum_mismatch_basis_points=[uint64]$TypedInput.policy.maximum_mismatch_basis_points
            maximum_candidate_error_basis_points=[uint64]$TypedInput.policy.maximum_candidate_error_basis_points
            shadow=$TypedInput.evidence.shadow
        }
        'canary'=[ordered]@{
            minimum_canary_samples=[uint64]$TypedInput.policy.minimum_canary_samples
            maximum_mismatch_basis_points=[uint64]$TypedInput.policy.maximum_mismatch_basis_points
            maximum_candidate_error_basis_points=[uint64]$TypedInput.policy.maximum_candidate_error_basis_points
            canary=$TypedInput.evidence.canary
        }
        'automatic-rollback'=[ordered]@{
            expected_previous_image_digest=[string]$TypedInput.policy.expected_previous_image_digest
            minimum_post_rollback_reads=[uint64]$TypedInput.policy.minimum_post_rollback_reads
            maximum_rollback_milliseconds=[uint64]$TypedInput.policy.maximum_rollback_milliseconds
            rollback=$TypedInput.evidence.rollback
        }
        'state-integrity'=[ordered]@{
            state_before_digest=[string]$TypedInput.evidence.state_before_digest
            state_after_rollback_digest=[string]$TypedInput.evidence.state_after_rollback_digest
            rollback_readiness=[string]$TypedInput.evidence.rollback.readiness
            rollback_state_integrity=[string]$TypedInput.evidence.rollback.state_integrity
        }
    }
    $checks=@()
    foreach($id in $checksRequired){
        $payload=[ordered]@{}
        foreach($entry in $common.GetEnumerator()){$payload[$entry.Key]=$entry.Value}
        $payload.check_id=$id
        foreach($entry in $specific[$id].GetEnumerator()){$payload[$entry.Key]=$entry.Value}
        $relative="$id.json"
        $path=Join-Path $artifacts $relative
        Json $payload $path
        $checks+=[ordered]@{
            id=$id;decision='pass'
            evidence_digest='sha256:'+(Get-FileHash $path -Algorithm SHA256).Hash.ToLowerInvariant()
            relative_path=$relative
        }
    }
    Json ([ordered]@{
        schema_version=1;component_id='rollout';source_revision=$Source
        candidate_image_digest=$Image;checks=$checks
    }) (Join-Path $Directory 'rollout-input.json')
}
function ComponentGate([string]$Directory){$report=Join-Path $Directory 'rollout-report.json';$text=(& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-compat-tests --bin component-evidence-gate -- --input (Join-Path $Directory 'rollout-input.json') --policy (Join-Path $rust 'docs\release-component-policy.json') --artifact-root (Join-Path $Directory 'artifacts') --output $report 2>&1|Out-String);if($LASTEXITCODE-ne0-or-not(Test-Path $report)){throw 'rollout component gate failed'};$doc=Get-Content $report -Raw|ConvertFrom-Json;if([string]$doc.component_id-cne'rollout'-or[string]$doc.decision-cne'pass'-or[int]$doc.check_count-ne4){throw 'rollout component report is invalid'}}
function AssertControlDetails([string]$Directory,$TypedInput){
    $a=Join-Path $Directory 'artifacts'
    $shadow=Get-Content (Join-Path $a 'shadow.json') -Raw|ConvertFrom-Json -Depth 20
    $canary=Get-Content (Join-Path $a 'canary.json') -Raw|ConvertFrom-Json -Depth 20
    $rollback=Get-Content (Join-Path $a 'automatic-rollback.json') -Raw|ConvertFrom-Json -Depth 20
    $state=Get-Content (Join-Path $a 'state-integrity.json') -Raw|ConvertFrom-Json -Depth 20
    if($null-eq$shadow.shadow-or$null-eq$shadow.minimum_shadow_samples-or
        $null-eq$shadow.maximum_mismatch_basis_points-or$null-eq$canary.canary-or
        $null-eq$canary.minimum_canary_samples-or$null-eq$canary.maximum_candidate_error_basis_points-or
        $null-eq$rollback.rollback-or$null-eq$rollback.minimum_post_rollback_reads-or
        $null-eq$rollback.maximum_rollback_milliseconds-or$null-eq$state.state_before_digest-or
        $null-eq$state.state_after_rollback_digest){
        throw 'rollout component omits control-detail binding'
    }
    $actualShadow=$shadow.shadow|ConvertTo-Json -Depth 16 -Compress
    $expectedShadow=$TypedInput.evidence.shadow|ConvertTo-Json -Depth 16 -Compress
    $actualCanary=$canary.canary|ConvertTo-Json -Depth 16 -Compress
    $expectedCanary=$TypedInput.evidence.canary|ConvertTo-Json -Depth 16 -Compress
    $actualRollback=$rollback.rollback|ConvertTo-Json -Depth 16 -Compress
    $expectedRollback=$TypedInput.evidence.rollback|ConvertTo-Json -Depth 16 -Compress
    if($actualShadow-cne$expectedShadow-or$actualCanary-cne$expectedCanary-or
        $actualRollback-cne$expectedRollback-or
        [uint64]$shadow.minimum_shadow_samples-ne[uint64]$TypedInput.policy.minimum_shadow_samples-or
        [uint64]$canary.minimum_canary_samples-ne[uint64]$TypedInput.policy.minimum_canary_samples-or
        [uint64]$rollback.minimum_post_rollback_reads-ne[uint64]$TypedInput.policy.minimum_post_rollback_reads-or
        [uint64]$rollback.maximum_rollback_milliseconds-ne[uint64]$TypedInput.policy.maximum_rollback_milliseconds-or
        [string]$state.state_before_digest-cne[string]$TypedInput.evidence.state_before_digest-or
        [string]$state.state_after_rollback_digest-cne[string]$TypedInput.evidence.state_after_rollback_digest){
        throw 'rollout component control-detail binding differs from typed input'
    }
}
function PassingInput([string]$Path,[string]$Source,[string]$Image){$d={param([char]$c)'sha256:'+([string]$c*64)};$stage={param([char]$c)[ordered]@{observation='observed';sample_count=10;mismatch_count=0;candidate_error_count=0;security_regression_count=0;observation_digest=&$d $c}};Json ([ordered]@{schema_version=1;policy=[ordered]@{expected_source_revision=$Source;expected_candidate_image_digest=$Image;expected_previous_image_digest=&$d 'c';minimum_shadow_samples=10;minimum_canary_samples=10;minimum_post_rollback_reads=2;maximum_mismatch_basis_points=0;maximum_candidate_error_basis_points=0;maximum_rollback_milliseconds=100};evidence=[ordered]@{source_revision=$Source;candidate_image_digest=$Image;previous_image_digest=&$d 'c';deployment_environment_digest=&$d 'd';traffic_policy_digest=&$d 'e';state_before_digest=&$d 'f';state_after_rollback_digest=&$d 'f';shadow=&$stage '1';canary=&$stage '2';rollback=[ordered]@{activation='automatic';trigger_observation_digest=&$d '3';restored_image_digest=&$d 'c';recovery_milliseconds=1;readiness='preserved';state_integrity='preserved';post_rollback_read_count=2;post_rollback_error_count=0}}}) $Path}
if($SelfTest){
    $root=Join-Path ([IO.Path]::GetTempPath()) ("tastegeo-rollout-component-{0}-{1}"-f$PID,[guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($root)|Out-Null
    try{
        $source='a'*40;$image='sha256:'+('b'*64)
        $input=Join-Path $root 'input.json';$gate=Join-Path $root 'gate.json'
        PassingInput $input $source $image
        $report=RolloutGate $input $gate
        ValidateReport $report $source $image
        $typedInput=Get-Content $input -Raw|ConvertFrom-Json -Depth 20
        $inputDigest='sha256:'+(Get-FileHash $input -Algorithm SHA256).Hash.ToLowerInvariant()
        $reportDigest='sha256:'+(Get-FileHash $gate -Algorithm SHA256).Hash.ToLowerInvariant()
        $component=Join-Path $root 'component'
        OutputSet $component $source $image $inputDigest $reportDigest $report $typedInput
        ComponentGate $component
        AssertControlDetails $component $typedInput
        $overwriteRejected=$false
        try{OutputSet $component $source $image $inputDigest $reportDigest $report $typedInput}catch{$overwriteRejected=$true}
        if(-not$overwriteRejected){throw 'rollout component overwrote existing output'}
        $signature=(& (Join-Path $PSScriptRoot 'verify-ssh-component-signature.ps1') -SelfTest -SelfTestEvidencePath (Join-Path $component 'rollout-report.json') -SelfTestComponentId rollout 2>&1|Out-String)
        if($LASTEXITCODE-ne0-or$signature-notmatch'EXTERNAL_COMPONENT_SIGNATURE_INPUT_SELF_TEST=PASS'){
            throw 'rollout component is incompatible with independent verification'
        }
        $weak=Get-Content (Join-Path $component 'rollout-input.json') -Raw|ConvertFrom-Json
        $weak.checks=@($weak.checks | Where-Object id -ne 'automatic-rollback')
        Json $weak (Join-Path $component 'rollout-input.json')
        $missing=(& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-compat-tests --bin component-evidence-gate -- --input (Join-Path $component 'rollout-input.json') --policy (Join-Path $rust 'docs\release-component-policy.json') --artifact-root (Join-Path $component 'artifacts') 2>&1|Out-String)
        if($LASTEXITCODE-eq0){throw 'rollout component accepted missing check'}
    }finally{if(Test-Path $root){[IO.Directory]::Delete($root,$true)}}
    Write-Output 'ROLLOUT_COMPONENT_EVIDENCE_SELF_TEST=PASS';exit 0
}
$required=@($ExpectedSourceCommit,$CandidateImageDigest,$ProductionRolloutInputPath,$OutputDirectory)
if(@($required|Where-Object{[string]::IsNullOrWhiteSpace($_)}).Count-ne0){
    throw 'rollout component arguments are incomplete'
}
$head=(& git -C $rust rev-parse HEAD 2>$null|Out-String).Trim()
$status=(& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null|Out-String).Trim()
if($LASTEXITCODE-ne0-or$head-cne$ExpectedSourceCommit-or-not[string]::IsNullOrWhiteSpace($status)){
    throw 'rollout evidence requires exact clean Rust source'
}
$input=Snapshot $ProductionRolloutInputPath
$output=[IO.Path]::GetFullPath($OutputDirectory)
$parent=Split-Path -Parent $output
if(-not(Test-Path $parent -PathType Container)-or(Test-Path $output)){
    throw 'rollout component output path is invalid'
}
$staging=Join-Path $parent ((Split-Path -Leaf $output)+".staging-$PID")
$component=Join-Path $parent ((Split-Path -Leaf $output)+".component-$PID")
if(Test-Path $staging){throw 'rollout gate staging exists'}
if(Test-Path $component){throw 'rollout component staging exists'}
try{
    [IO.Directory]::CreateDirectory($staging)|Out-Null
    $gatePath=Join-Path $staging 'production-rollout-report.json'
    $report=RolloutGate $input.Path $gatePath
    ValidateReport $report $ExpectedSourceCommit $CandidateImageDigest
    $typedInput=Get-Content $input.Path -Raw|ConvertFrom-Json -Depth 20
    $gate=Snapshot $gatePath
    Unchanged $input
    OutputSet $component $ExpectedSourceCommit $CandidateImageDigest `
        $input.Digest $gate.Digest $report $typedInput
    ComponentGate $component
    AssertControlDetails $component $typedInput
    Unchanged $input;Unchanged $gate
    $post=(& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null|Out-String).Trim()
    if(-not[string]::IsNullOrWhiteSpace($post)){
        throw 'Rust source changed during rollout assembly'
    }
    Move-Item $gatePath (Join-Path $component 'production-rollout-report.json')
    [IO.Directory]::Delete($staging,$true)
    Move-Item $component $output
    Write-Output 'ROLLOUT_COMPONENT_CHECK_COUNT=4'
    Write-Output 'ROLLOUT_COMPONENT_EVIDENCE_GATE=PASS'
}catch{
    foreach($path in @($staging,$component)){
        if($path -and (Test-Path $path)){Remove-Item $path -Recurse -Force}
    }
    throw
}
