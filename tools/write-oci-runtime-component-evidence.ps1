param(
    [ValidatePattern('^[0-9a-f]{40}$')][string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')][string]$CandidateImageDigest,
    [string]$RuntimeArchivePath,
    [string]$HostedBuildEvidenceDirectory,
    [string]$ProductionRuntimeInputPath,
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$requiredChecks = @('immutable-image', 'non-root', 'read-only-root', 'network-isolation', 'production-mounts', 'health-termination')

function Get-Snapshot([string]$Path, [long]$MaximumBytes, [string]$Label) {
    $item=Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if($item.PSIsContainer -or $null-ne$item.LinkType -or $item.Length-le0 -or $item.Length-gt$MaximumBytes){throw "$Label is not a bounded regular file"}
    [pscustomobject]@{Path=$item.FullName;Bytes=[long]$item.Length;Digest='sha256:'+(Get-FileHash $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}
}
function Assert-Unchanged($Snapshot,[long]$MaximumBytes,[string]$Label){$now=Get-Snapshot $Snapshot.Path $MaximumBytes $Label;if($now.Bytes-ne$Snapshot.Bytes-or$now.Digest-cne$Snapshot.Digest){throw "$Label changed during OCI component assembly"}}
function Get-TreeSnapshot([string]$Path,[string]$Label){$root=[IO.Path]::GetFullPath($Path);if(-not(Test-Path $root -PathType Container)){throw "$Label is missing"};$files=@(Get-ChildItem $root -Recurse -File -Force|Sort-Object FullName);if($files.Count-eq0){throw "$Label is empty"};$rows=@();foreach($file in $files){if($null-ne$file.LinkType-or$file.Length-le0-or$file.Length-gt16MB){throw "$Label contains an invalid file"};$relative=[IO.Path]::GetRelativePath($root,$file.FullName).Replace('\','/');if($relative.StartsWith('../')-or[IO.Path]::IsPathRooted($relative)){throw "$Label contains an escaped path"};$rows+="${relative}`t$($file.Length)`t$((Get-FileHash $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant())"};$bytes=[Text.Encoding]::UTF8.GetBytes(($rows-join"`n")+"`n");try{$digest='sha256:'+[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()}finally{[Array]::Clear($bytes,0,$bytes.Length)};[pscustomobject]@{Path=$root;Count=$files.Count;Digest=$digest}}
function Assert-TreeUnchanged($Snapshot,[string]$Label){$now=Get-TreeSnapshot $Snapshot.Path $Label;if($now.Count-ne$Snapshot.Count-or$now.Digest-cne$Snapshot.Digest){throw "$Label changed during OCI component assembly"}}
function Write-Json($Value,[string]$Path){$json=(($Value|ConvertTo-Json -Depth 20)-replace "`r",'')+"`n";[IO.File]::WriteAllText($Path,$json,[Text.UTF8Encoding]::new($false))}

function Invoke-OciGate([string]$Input,[string]$Output){$text=(& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-compat-tests --bin oci-runtime-gate -- --input $Input --output $Output 2>&1|Out-String);if($LASTEXITCODE-ne0-or-not(Test-Path $Output -PathType Leaf)){throw 'production OCI runtime evidence did not pass'};Get-Content $Output -Raw|ConvertFrom-Json -Depth 16}
function Assert-Report($Report,[string]$Source,[string]$Image,[string]$ArchiveDigest){
    $expected=@('schema_version','decision','reason','source_revision','candidate_image_digest','runtime_archive_digest','deployment_environment_digest','data_manifest_digest','cache_manifest_digest','state_manifest_digest','runtime_instances','safe_read_count','authorized_write_count','graceful_shutdown_milliseconds')|Sort-Object
    $actual=@($Report.PSObject.Properties.Name|Sort-Object)
    if(@(Compare-Object $actual $expected -SyncWindow 0).Count-ne0-or[int]$Report.schema_version-ne1-or[string]$Report.decision-cne'pass'-or[string]$Report.reason-cne'oci-runtime-passed'-or[string]$Report.source_revision-cne$Source-or[string]$Report.candidate_image_digest-cne$Image-or[string]$Report.runtime_archive_digest-cne$ArchiveDigest){throw 'OCI runtime PASS report identity or shape is invalid'}
    foreach($field in @('candidate_image_digest','runtime_archive_digest','deployment_environment_digest','data_manifest_digest','cache_manifest_digest','state_manifest_digest')){if([string]$Report.$field-cnotmatch'^sha256:[0-9a-f]{64}$'){throw 'OCI runtime PASS report digest is invalid'}}
    if([uint64]$Report.runtime_instances-lt2-or[uint64]$Report.safe_read_count-eq0-or[uint64]$Report.authorized_write_count-eq0){throw 'OCI runtime PASS report cardinality is invalid'}
}

function Get-RuntimeDetails($TypedInput, $Report) {
    $policy = $TypedInput.policy
    $evidence = $TypedInput.evidence
    [ordered]@{
        'immutable-image' = [ordered]@{
            archive_verified = $true
            observation = [string]$evidence.observation
            immutable_image = [string]$evidence.immutable_image
        }
        'non-root' = [ordered]@{
            runtime_instances = [uint16]$Report.runtime_instances
            minimum_runtime_instances = [uint16]$policy.minimum_runtime_instances
            runtime_non_root = [string]$evidence.runtime_non_root
        }
        'read-only-root' = [ordered]@{
            root_read_only = [string]$evidence.root_read_only
        }
        'network-isolation' = [ordered]@{
            network_isolated = [string]$evidence.network_isolated
            capabilities_dropped = [string]$evidence.capabilities_dropped
            no_new_privileges = [string]$evidence.no_new_privileges
        }
        'production-mounts' = [ordered]@{
            data_manifest_digest = [string]$Report.data_manifest_digest
            cache_manifest_digest = [string]$Report.cache_manifest_digest
            state_manifest_digest = [string]$Report.state_manifest_digest
            safe_read_count = [uint64]$Report.safe_read_count
            minimum_safe_read_count = [uint64]$policy.minimum_safe_read_count
            authorized_write_count = [uint64]$Report.authorized_write_count
            minimum_authorized_write_count = [uint64]$policy.minimum_authorized_write_count
            data_mount_read_only = [string]$evidence.data_mount_read_only
            data_integrity_preserved = [string]$evidence.data_integrity_preserved
            cache_mount_writable = [string]$evidence.cache_mount_writable
            cache_restart_stable = [string]$evidence.cache_restart_stable
            state_mount_writable = [string]$evidence.state_mount_writable
            state_restart_stable = [string]$evidence.state_restart_stable
        }
        'health-termination' = [ordered]@{
            error_count = [uint64]$evidence.error_count
            health_passed = [string]$evidence.health_passed
            graceful_shutdown_observed = [string]$evidence.graceful_shutdown_observed
            graceful_shutdown_exit_code = [int]$evidence.graceful_shutdown_exit_code
            graceful_shutdown_milliseconds = [uint64]$Report.graceful_shutdown_milliseconds
            maximum_graceful_shutdown_milliseconds = [uint64]$policy.maximum_graceful_shutdown_milliseconds
        }
    }
}

function Write-OutputSet([string]$Directory,[string]$Source,[string]$Image,[string]$ArchiveDigest,[string]$HostedDigest,[string]$InputDigest,[string]$ReportDigest,$Report,$TypedInput){
    if ([int]$TypedInput.schema_version -ne 1 -or
        [string]$TypedInput.policy.expected_source_revision -cne $Source -or
        [string]$TypedInput.policy.expected_candidate_image_digest -cne $Image -or
        [string]$TypedInput.policy.expected_runtime_archive_digest -cne $ArchiveDigest -or
        [string]$TypedInput.evidence.source_revision -cne $Source -or
        [string]$TypedInput.evidence.candidate_image_digest -cne $Image -or
        [string]$TypedInput.evidence.runtime_archive_digest -cne $ArchiveDigest -or
        [string]$TypedInput.evidence.deployment_environment_digest -cne [string]$Report.deployment_environment_digest) {
        throw 'OCI typed input identity is invalid'
    }
    if(Test-Path $Directory){throw 'OCI component output directory already exists'};[IO.Directory]::CreateDirectory($Directory)|Out-Null;$artifacts=Join-Path $Directory 'artifacts';[IO.Directory]::CreateDirectory($artifacts)|Out-Null
    $common=[ordered]@{schema_version=1;decision='pass';source_revision=$Source;candidate_image_digest=$Image;runtime_archive_digest=$ArchiveDigest;hosted_build_evidence_digest=$HostedDigest;production_input_digest=$InputDigest;production_report_digest=$ReportDigest;deployment_environment_digest=[string]$Report.deployment_environment_digest}
    $specific=Get-RuntimeDetails $TypedInput $Report
    $checks=@();foreach($id in $requiredChecks){$payload=[ordered]@{};foreach($e in $common.GetEnumerator()){$payload[$e.Key]=$e.Value};$payload.check_id=$id;foreach($e in $specific[$id].GetEnumerator()){$payload[$e.Key]=$e.Value};$relative="$id.json";$path=Join-Path $artifacts $relative;Write-Json $payload $path;$checks+=[ordered]@{id=$id;decision='pass';evidence_digest='sha256:'+(Get-FileHash $path -Algorithm SHA256).Hash.ToLowerInvariant();relative_path=$relative}}
    Write-Json ([ordered]@{schema_version=1;component_id='oci-runtime';source_revision=$Source;candidate_image_digest=$Image;checks=$checks}) (Join-Path $Directory 'oci-runtime-input.json')
}
function Invoke-Component([string]$Directory){$report=Join-Path $Directory 'oci-runtime-report.json';$text=(& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-compat-tests --bin component-evidence-gate -- --input (Join-Path $Directory 'oci-runtime-input.json') --policy (Join-Path $rust 'docs\release-component-policy.json') --artifact-root (Join-Path $Directory 'artifacts') --output $report 2>&1|Out-String);if($LASTEXITCODE-ne0-or-not(Test-Path $report -PathType Leaf)){throw 'OCI component evidence gate failed'};$doc=Get-Content $report -Raw|ConvertFrom-Json;if([string]$doc.component_id-cne'oci-runtime'-or[string]$doc.decision-cne'pass'-or[int]$doc.check_count-ne6){throw 'OCI component report is invalid'}}

function New-SelfTestInput($Report) {
    [pscustomobject]@{
        schema_version = 1
        policy = [pscustomobject]@{
            expected_source_revision = $Report.source_revision
            expected_candidate_image_digest = $Report.candidate_image_digest
            expected_runtime_archive_digest = $Report.runtime_archive_digest
            minimum_runtime_instances = 2
            minimum_safe_read_count = 2
            minimum_authorized_write_count = 1
            maximum_graceful_shutdown_milliseconds = 10000
        }
        evidence = [pscustomobject]@{
            source_revision = $Report.source_revision
            candidate_image_digest = $Report.candidate_image_digest
            runtime_archive_digest = $Report.runtime_archive_digest
            deployment_environment_digest = $Report.deployment_environment_digest
            data_manifest_digest = $Report.data_manifest_digest
            cache_manifest_digest = $Report.cache_manifest_digest
            state_manifest_digest = $Report.state_manifest_digest
            observation = 'observed'
            runtime_instances = $Report.runtime_instances
            safe_read_count = $Report.safe_read_count
            authorized_write_count = $Report.authorized_write_count
            error_count = 0
            immutable_image = 'preserved'
            runtime_non_root = 'preserved'
            root_read_only = 'preserved'
            network_isolated = 'preserved'
            capabilities_dropped = 'preserved'
            no_new_privileges = 'preserved'
            data_mount_read_only = 'preserved'
            data_integrity_preserved = 'preserved'
            cache_mount_writable = 'preserved'
            cache_restart_stable = 'preserved'
            state_mount_writable = 'preserved'
            state_restart_stable = 'preserved'
            health_passed = 'preserved'
            graceful_shutdown_observed = 'preserved'
            graceful_shutdown_exit_code = 0
            graceful_shutdown_milliseconds = $Report.graceful_shutdown_milliseconds
        }
    }
}

function Assert-RuntimeDetailBinding([string]$Directory, $TypedInput) {
    $report = [pscustomobject]@{
        runtime_instances = $TypedInput.evidence.runtime_instances
        safe_read_count = $TypedInput.evidence.safe_read_count
        authorized_write_count = $TypedInput.evidence.authorized_write_count
        data_manifest_digest = $TypedInput.evidence.data_manifest_digest
        cache_manifest_digest = $TypedInput.evidence.cache_manifest_digest
        state_manifest_digest = $TypedInput.evidence.state_manifest_digest
        graceful_shutdown_milliseconds = $TypedInput.evidence.graceful_shutdown_milliseconds
    }
    $expected = Get-RuntimeDetails $TypedInput $report
    $commonNames = @('schema_version','decision','source_revision','candidate_image_digest',
        'runtime_archive_digest','hosted_build_evidence_digest','production_input_digest',
        'production_report_digest','deployment_environment_digest','check_id')
    foreach ($id in $requiredChecks) {
        $actual = Get-Content -Raw -LiteralPath (Join-Path $Directory "artifacts\$id.json") |
            ConvertFrom-Json -Depth 20
        $actualDetail = [ordered]@{}
        foreach ($property in $actual.PSObject.Properties) {
            if ($property.Name -notin $commonNames) {
                $actualDetail[$property.Name] = $property.Value
            }
        }
        $actualJson = $actualDetail | ConvertTo-Json -Depth 20 -Compress
        $expectedJson = $expected[$id] | ConvertTo-Json -Depth 20 -Compress
        if ($actualJson -cne $expectedJson) {
            throw 'OCI component runtime-detail binding differs from typed input'
        }
    }
}

if($SelfTest){$root=Join-Path ([IO.Path]::GetTempPath()) ("tastegeo-oci-component-{0}-{1}"-f$PID,[guid]::NewGuid().ToString('N'));try{$report=[pscustomobject]@{schema_version=1;decision='pass';reason='oci-runtime-passed';source_revision='a'*40;candidate_image_digest='sha256:'+('b'*64);runtime_archive_digest='sha256:'+('c'*64);deployment_environment_digest='sha256:'+('d'*64);data_manifest_digest='sha256:'+('e'*64);cache_manifest_digest='sha256:'+('f'*64);state_manifest_digest='sha256:'+('1'*64);runtime_instances=2;safe_read_count=10;authorized_write_count=5;graceful_shutdown_milliseconds=1};$typedInput=New-SelfTestInput $report;Assert-Report $report $report.source_revision $report.candidate_image_digest $report.runtime_archive_digest;Write-OutputSet $root $report.source_revision $report.candidate_image_digest $report.runtime_archive_digest ('sha256:'+('2'*64)) ('sha256:'+('3'*64)) ('sha256:'+('4'*64)) $report $typedInput;Invoke-Component $root;Assert-RuntimeDetailBinding $root $typedInput;$signature=(& (Join-Path $PSScriptRoot 'verify-ssh-component-signature.ps1') -SelfTest -SelfTestEvidencePath (Join-Path $root 'oci-runtime-report.json') -SelfTestComponentId oci-runtime 2>&1|Out-String);if($LASTEXITCODE-ne0-or$signature-notmatch'EXTERNAL_COMPONENT_SIGNATURE_INPUT_SELF_TEST=PASS'){throw 'OCI component is incompatible with independent verification'};$overwrite=$false;try{Write-OutputSet $root $report.source_revision $report.candidate_image_digest $report.runtime_archive_digest ('sha256:'+('2'*64)) ('sha256:'+('3'*64)) ('sha256:'+('4'*64)) $report $typedInput}catch{$overwrite=$true};if(-not$overwrite){throw 'OCI component accepted overwrite'};$input=Join-Path $root 'oci-runtime-input.json';$weak=Get-Content $input -Raw|ConvertFrom-Json;$weak.checks=@($weak.checks|Where-Object id-ne'production-mounts');Write-Json $weak $input;$missing=(& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-compat-tests --bin component-evidence-gate -- --input $input --policy (Join-Path $rust 'docs\release-component-policy.json') --artifact-root (Join-Path $root 'artifacts') 2>&1|Out-String);if($LASTEXITCODE-eq0){throw 'OCI component accepted a missing check'}}finally{if(Test-Path $root){[IO.Directory]::Delete($root,$true)}};Write-Output 'OCI_RUNTIME_COMPONENT_EVIDENCE_SELF_TEST=PASS';exit 0}

$required=@($ExpectedSourceCommit,$CandidateImageDigest,$RuntimeArchivePath,$HostedBuildEvidenceDirectory,$ProductionRuntimeInputPath,$OutputDirectory);if(@($required|Where-Object{[string]::IsNullOrWhiteSpace($_)}).Count-ne0){throw 'OCI component arguments are incomplete'}
$head=(& git -C $rust rev-parse HEAD 2>$null|Out-String).Trim();$status=(& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null|Out-String).Trim();if($LASTEXITCODE-ne0-or$head-cne$ExpectedSourceCommit-or-not[string]::IsNullOrWhiteSpace($status)){throw 'OCI release evidence requires the exact clean Rust source revision'}
$archive=Get-Snapshot $RuntimeArchivePath 1GB 'runtime archive';$input=Get-Snapshot $ProductionRuntimeInputPath 1MB 'production OCI input';$hostedTree=Get-TreeSnapshot $HostedBuildEvidenceDirectory 'hosted build evidence';$buildEvidence=Get-Snapshot (Join-Path $HostedBuildEvidenceDirectory 'network-isolated-build.json') 16MB 'hosted build evidence';$buildDoc=Get-Content $buildEvidence.Path -Raw|ConvertFrom-Json -Depth 16
if([string]$buildDoc.source_commit-cne$ExpectedSourceCommit-or[string]$buildDoc.runtime_image_id-cne$CandidateImageDigest-or('sha256:'+[string]$buildDoc.runtime_archive_sha256)-cne$archive.Digest){throw 'hosted OCI identity differs from requested component binding'}
$output=[IO.Path]::GetFullPath($OutputDirectory);$parent=Split-Path -Parent $output;if(-not(Test-Path $parent -PathType Container)-or(Test-Path $output)){throw 'OCI component output path is invalid'};$staging=Join-Path $parent ((Split-Path -Leaf $output)+".staging-$PID");$component=Join-Path $parent ((Split-Path -Leaf $output)+".component-$PID");if(Test-Path $staging){throw 'OCI component staging exists'};if(Test-Path $component){throw 'OCI component assembly staging exists'}
try{$hosted=(& (Join-Path $PSScriptRoot 'test-hosted-runtime-artifact.ps1') -ArchivePath $archive.Path -EvidenceDirectory $HostedBuildEvidenceDirectory -ExpectedSourceCommit $ExpectedSourceCommit 2>&1|Out-String);if($LASTEXITCODE-ne0-or$hosted-notmatch'HOSTED_RUNTIME_ARTIFACT_GATE=PASS'){throw 'hosted OCI archive validation failed'};[IO.Directory]::CreateDirectory($staging)|Out-Null;$gatePath=Join-Path $staging 'production-oci-report.json';$report=Invoke-OciGate $input.Path $gatePath;Assert-Report $report $ExpectedSourceCommit $CandidateImageDigest $archive.Digest;$typedInput=Get-Content -Raw -LiteralPath $input.Path|ConvertFrom-Json -Depth 20;$gate=Get-Snapshot $gatePath 1MB 'production OCI report';Assert-Unchanged $archive 1GB 'runtime archive';Assert-Unchanged $input 1MB 'production OCI input';Assert-TreeUnchanged $hostedTree 'hosted build evidence';Write-OutputSet $component $ExpectedSourceCommit $CandidateImageDigest $archive.Digest $hostedTree.Digest $input.Digest $gate.Digest $report $typedInput;Invoke-Component $component;Assert-RuntimeDetailBinding $component $typedInput;$post=(& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null|Out-String).Trim();if(-not[string]::IsNullOrWhiteSpace($post)){throw 'Rust source changed during OCI component assembly'};Move-Item $gatePath (Join-Path $component 'production-oci-report.json');[IO.Directory]::Delete($staging,$true);Move-Item $component $output;Write-Output 'OCI_RUNTIME_COMPONENT_CHECK_COUNT=6';Write-Output 'OCI_RUNTIME_COMPONENT_EVIDENCE_GATE=PASS'}catch{foreach($path in @($staging,$component)){if($path-and(Test-Path $path)){Remove-Item $path -Recurse -Force}};throw}
