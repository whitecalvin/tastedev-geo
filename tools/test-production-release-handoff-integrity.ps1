param(
    [Parameter(Mandatory)]
    [string]$HandoffDirectory
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$suitePolicyPath = Join-Path $rust 'docs\ogc-cite-suite-policy.json'
$suitePolicy = Get-Content -Raw -LiteralPath $suitePolicyPath | ConvertFrom-Json -Depth 16
$suitePolicyDigest = 'sha256:' + (
    Get-FileHash -LiteralPath $suitePolicyPath -Algorithm SHA256).Hash.ToLowerInvariant()
$suitePolicyByReport = @{}
foreach ($report in @($suitePolicy.reports)) {
    $suitePolicyByReport[[string]$report.report_id] = $report
}
$expectedFiles = [ordered]@{
    'ogc-cite' = 'ogc-cite-evidence.json'
    'ogc-cite-runner-statement' = 'ogc-cite-execution-statement.json'
    'production-distributed' = 'production-distributed-input.json'
    'production-oci' = 'oci-runtime-input.json'
    'production-rollout' = 'production-rollout-input.json'
    'migration-recovery' = 'migration-recovery-input.json'
}

function Assert-ExactProperties($Value, [string[]]$Expected, [string]$Label) {
    $actual = @($Value.PSObject.Properties.Name | Sort-Object)
    $wanted = @($Expected | Sort-Object)
    if (@(Compare-Object $actual $wanted -SyncWindow 0).Count -ne 0) {
        throw "$Label property set is invalid"
    }
}

function Assert-UniqueJsonKeys {
    param([System.Text.Json.JsonElement]$Element, [int]$Depth = 0)
    if ($Depth -gt 64) { throw 'production handoff JSON depth exceeds policy' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) {
                throw 'production handoff JSON contains a duplicate key'
            }
            Assert-UniqueJsonKeys $property.Value ($Depth + 1)
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        foreach ($item in $Element.EnumerateArray()) {
            Assert-UniqueJsonKeys $item ($Depth + 1)
        }
    }
}

function Get-RegularSnapshot([string]$Path, [string]$Label) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or
        $item.Length -le 0 -or $item.Length -gt 1MB) {
        throw "$Label is not a bounded regular file"
    }
    [pscustomobject]@{
        Path = $item.FullName
        Bytes = [long]$item.Length
        Digest = 'sha256:' + (Get-FileHash -LiteralPath $item.FullName `
                -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Read-StrictJson($Snapshot, [string]$Label) {
    $bytes = [IO.File]::ReadAllBytes($Snapshot.Path)
    $digest = 'sha256:' + [Convert]::ToHexString(
        [Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    if ($bytes.Length -ne $Snapshot.Bytes -or $digest -cne $Snapshot.Digest) {
        [Array]::Clear($bytes, 0, $bytes.Length)
        throw "$Label changed before parsing"
    }
    $memory = [IO.MemoryStream]::new($bytes, $false)
    $document = $null
    try {
        $options = [System.Text.Json.JsonDocumentOptions]::new()
        $options.MaxDepth = 64
        $options.CommentHandling = [System.Text.Json.JsonCommentHandling]::Disallow
        $options.AllowTrailingCommas = $false
        $document = [System.Text.Json.JsonDocument]::Parse($memory, $options)
        Assert-UniqueJsonKeys $document.RootElement
        $text = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
        return $text | ConvertFrom-Json -Depth 64
    } catch {
        throw "$Label is not strict UTF-8 JSON"
    } finally {
        if ($null -ne $document) { $document.Dispose() }
        $memory.Dispose()
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Assert-BoundIdentity($Value, [string]$SourceCommit, [string]$ImageDigest) {
    $counts = [ordered]@{ Source = 0; Image = 0 }
    function Visit($Node) {
        if ($null -eq $Node -or $Node -is [string] -or $Node.GetType().IsPrimitive) { return }
        if ($Node -is [Collections.IEnumerable] -and $Node -isnot [pscustomobject]) {
            foreach ($item in $Node) { Visit $item }
            return
        }
        foreach ($property in $Node.PSObject.Properties) {
            if ($property.Name -in @('source_commit', 'source_revision', 'expected_source_revision')) {
                $counts.Source++
                if ([string]$property.Value -cne $SourceCommit) {
                    throw 'production handoff source identity differs'
                }
            } elseif ($property.Name -in @(
                    'candidate_image_digest', 'expected_candidate_image_digest')) {
                $counts.Image++
                if ([string]$property.Value -cne $ImageDigest) {
                    throw 'production handoff image identity differs'
                }
            } else {
                Visit $property.Value
            }
        }
    }
    Visit $Value
    if ($counts.Source -eq 0 -or $counts.Image -eq 0) {
        throw 'production handoff input lacks a release identity'
    }
}

function Invoke-HoldGate([string]$Binary, [string]$InputPath, [string]$Directory) {
    $report = Join-Path $Directory "$Binary-unexpected-report.json"
    $null = (& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') `
            -p tastegeo-compat-tests --bin $Binary -- --input $InputPath --output $report 2>&1 |
        Out-String)
    if ($LASTEXITCODE -ne 3 -or (Test-Path -LiteralPath $report)) {
        throw 'production handoff typed input is not HOLD-safe'
    }
}

$directory = Get-Item -LiteralPath $HandoffDirectory -Force -ErrorAction Stop
if (-not $directory.PSIsContainer -or $null -ne $directory.LinkType) {
    throw 'production handoff root is not a regular directory'
}
$children = @(Get-ChildItem -LiteralPath $directory.FullName -Force)
if ($children.Count -ne 7 -or @($children | Where-Object PSIsContainer).Count -ne 0) {
    throw 'production handoff inventory is invalid'
}

$manifestSnapshot = Get-RegularSnapshot (Join-Path $directory.FullName 'handoff-manifest.json') `
    'production handoff manifest'
$manifest = Read-StrictJson $manifestSnapshot 'production handoff manifest'
Assert-ExactProperties $manifest @(
    'schema_version', 'release_evidence', 'source_revision', 'candidate_image_digest', 'inputs'
) 'production handoff manifest'
if ($manifest.schema_version -ne 1 -or $manifest.release_evidence -ne $false -or
    [string]$manifest.source_revision -notmatch '^[0-9a-f]{40}$' -or
    [string]$manifest.candidate_image_digest -notmatch '^sha256:[0-9a-f]{64}$') {
    throw 'production handoff manifest metadata is invalid'
}

$records = @($manifest.inputs)
if ($records.Count -ne $expectedFiles.Count) {
    throw 'production handoff manifest cardinality is invalid'
}
$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($record in $records) {
    Assert-ExactProperties $record @('id', 'state', 'relative_path', 'sha256') `
        'production handoff record'
    if (-not $expectedFiles.Contains([string]$record.id) -or
        -not $seen.Add([string]$record.id) -or $record.state -cne 'hold' -or
        [string]$record.relative_path -cne $expectedFiles[[string]$record.id] -or
        [string]$record.sha256 -notmatch '^sha256:[0-9a-f]{64}$') {
        throw 'production handoff record is invalid'
    }
    $snapshot = Get-RegularSnapshot (Join-Path $directory.FullName $record.relative_path) `
        'production handoff input'
    if ($snapshot.Digest -cne [string]$record.sha256) {
        throw 'production handoff input digest differs from manifest'
    }
    $document = Read-StrictJson $snapshot 'production handoff input'
    Assert-BoundIdentity $document ([string]$manifest.source_revision) `
        ([string]$manifest.candidate_image_digest)
}

$ogc = Read-StrictJson (Get-RegularSnapshot `
        (Join-Path $directory.FullName $expectedFiles['ogc-cite']) 'OGC handoff input') `
    'OGC handoff input'
if (@($ogc.reports).Count -ne 7 -or
    @($ogc.reports | Where-Object {
            [uint64]$_.bytes -ne 0 -or [string]$_.sha256 -cne ('0' * 64)
        }).Count -ne 0) {
    throw 'OGC handoff report placeholders are not HOLD-safe'
}
if ([string]$ogc.suite_policy_sha256 -cne $suitePolicyDigest -or
    [string]$ogc.teamengine_version -cne [string]$suitePolicy.teamengine.version -or
    [string]$ogc.teamengine_commit -cne [string]$suitePolicy.teamengine.commit) {
    throw 'OGC handoff does not bind the checked-in suite policy'
}
foreach ($report in @($ogc.reports)) {
    $pin = $suitePolicyByReport[[string]$report.report_id]
    if ($null -eq $pin -or
        [string]$report.case_id -cne [string]$pin.case_id -or
        [string]$report.service -cne [string]$pin.service -or
        [string]$report.version -cne [string]$pin.protocol_version -or
        [string]$report.suite_id -cne [string]$pin.suite_id -or
        [string]$report.suite_version -cne [string]$pin.suite_version -or
        [string]$report.suite_commit -cne [string]$pin.suite_commit) {
        throw 'OGC handoff suite report differs from the checked-in policy'
    }
}
$ogcStatement = Read-StrictJson (Get-RegularSnapshot `
        (Join-Path $directory.FullName $expectedFiles['ogc-cite-runner-statement']) `
        'OGC handoff runner statement') 'OGC handoff runner statement'
$ogcReports = @($ogc.reports) | ConvertTo-Json -Depth 16 -Compress
$statementReports = @($ogcStatement.reports) | ConvertTo-Json -Depth 16 -Compress
if ($ogc.schema_version -ne 3 -or $ogcStatement.schema_version -ne 2 -or
    [string]$ogcStatement.suite_policy_sha256 -cne $suitePolicyDigest -or
    [string]$ogcStatement.suite_policy_sha256 -cne [string]$ogc.suite_policy_sha256 -or
    [string]$ogcStatement.teamengine_version -cne [string]$ogc.teamengine_version -or
    [string]$ogcStatement.teamengine_commit -cne [string]$ogc.teamengine_commit -or
    [string]$ogcStatement.runner_environment_digest -cne [string]$ogc.runner_environment_digest -or
    [string]$ogcStatement.runner_identity_digest -cne
        [string]$ogc.runner_attestation.runner_identity_digest -or
    $statementReports -cne $ogcReports) {
    throw 'OGC handoff runner statement differs from its manifest'
}

Invoke-HoldGate 'production-distributed-gate' `
    (Join-Path $directory.FullName $expectedFiles['production-distributed']) $directory.FullName
Invoke-HoldGate 'oci-runtime-gate' `
    (Join-Path $directory.FullName $expectedFiles['production-oci']) $directory.FullName
Invoke-HoldGate 'production-rollout-gate' `
    (Join-Path $directory.FullName $expectedFiles['production-rollout']) $directory.FullName
Invoke-HoldGate 'migration-recovery-gate' `
    (Join-Path $directory.FullName $expectedFiles['migration-recovery']) $directory.FullName

foreach ($record in $records) {
    $snapshot = Get-RegularSnapshot (Join-Path $directory.FullName $record.relative_path) `
        'production handoff input'
    if ($snapshot.Digest -cne [string]$record.sha256) {
        throw 'production handoff input changed during verification'
    }
}
$finalManifest = Get-RegularSnapshot (Join-Path $directory.FullName 'handoff-manifest.json') `
    'production handoff manifest'
if ($finalManifest.Digest -cne $manifestSnapshot.Digest -or
    $finalManifest.Bytes -ne $manifestSnapshot.Bytes -or
    @(Get-ChildItem -LiteralPath $directory.FullName -Force).Count -ne 7) {
    throw 'production handoff inventory changed during verification'
}
Write-Output 'PRODUCTION_RELEASE_HANDOFF_FILE_COUNT=7'
Write-Output 'PRODUCTION_RELEASE_HANDOFF_INTEGRITY_GATE=HOLD'
exit 0
