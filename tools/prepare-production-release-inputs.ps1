param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$CandidateImageDigest,
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$templateRoot = Join-Path $rust 'docs'
$suitePolicyPath = Join-Path $templateRoot 'ogc-cite-suite-policy.json'
$suitePolicy = Get-Content -Raw -LiteralPath $suitePolicyPath | ConvertFrom-Json -Depth 16
$suitePolicyDigest = 'sha256:' + (
    Get-FileHash -LiteralPath $suitePolicyPath -Algorithm SHA256).Hash.ToLowerInvariant()
$templates = [ordered]@{
    'ogc-cite' = 'ogc-cite-evidence.template.json'
    'ogc-cite-runner-statement' = 'ogc-cite-execution-statement.template.json'
    'production-distributed' = 'production-distributed-input.template.json'
    'production-oci' = 'oci-runtime-input.template.json'
    'production-rollout' = 'production-rollout-input.template.json'
    'migration-recovery' = 'migration-recovery-input.template.json'
}
$outputNames = [ordered]@{
    'ogc-cite' = 'ogc-cite-evidence.json'
    'ogc-cite-runner-statement' = 'ogc-cite-execution-statement.json'
    'production-distributed' = 'production-distributed-input.json'
    'production-oci' = 'oci-runtime-input.json'
    'production-rollout' = 'production-rollout-input.json'
    'migration-recovery' = 'migration-recovery-input.json'
}

function Write-CanonicalJson($Value, [string]$Path) {
    $json = (($Value | ConvertTo-Json -Depth 64) -replace "`r", '') + "`n"
    [IO.File]::WriteAllText($Path, $json, [Text.UTF8Encoding]::new($false))
}

function Set-BoundIdentity($Value, [string]$SourceCommit, [string]$ImageDigest) {
    if ($null -eq $Value -or $Value -is [string] -or $Value.GetType().IsPrimitive) { return }
    if ($Value -is [Collections.IEnumerable] -and $Value -isnot [pscustomobject]) {
        foreach ($item in $Value) { Set-BoundIdentity $item $SourceCommit $ImageDigest }
        return
    }
    foreach ($property in $Value.PSObject.Properties) {
        if ($property.Name -in @('source_commit', 'source_revision', 'expected_source_revision')) {
            $property.Value = $SourceCommit
        } elseif ($property.Name -in @('candidate_image_digest', 'expected_candidate_image_digest')) {
            $property.Value = $ImageDigest
        } else {
            Set-BoundIdentity $property.Value $SourceCommit $ImageDigest
        }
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
                if ([string]$property.Value -cne $SourceCommit) { throw 'handoff source identity differs' }
            } elseif ($property.Name -in @('candidate_image_digest', 'expected_candidate_image_digest')) {
                $counts.Image++
                if ([string]$property.Value -cne $ImageDigest) { throw 'handoff image identity differs' }
            } else { Visit $property.Value }
        }
    }
    Visit $Value
    if ($counts.Source -eq 0 -or $counts.Image -eq 0) {
        throw 'handoff template lacks a required release identity'
    }
}

function Assert-NewOutputTarget([string]$Path, [string]$RustRoot) {
    $fullPath = [IO.Path]::GetFullPath($Path)
    $parent = Split-Path -Parent $fullPath
    if (-not (Test-Path -LiteralPath $parent -PathType Container) -or
        $fullPath.StartsWith($RustRoot + [IO.Path]::DirectorySeparatorChar,
            [StringComparison]::OrdinalIgnoreCase)) {
        throw 'production handoff output must be a new directory outside the Rust source tree'
    }
    if (Test-Path -LiteralPath $fullPath) {
        throw 'production handoff output already exists'
    }
    return $fullPath
}

function Invoke-HoldGate([string]$Binary, [string]$InputPath, [string]$Directory) {
    $reportPath = Join-Path $Directory "$Binary-unexpected-report.json"
    $output = (& cargo run --quiet --manifest-path (Join-Path $rust 'Cargo.toml') `
            -p tastegeo-compat-tests --bin $Binary -- --input $InputPath --output $reportPath 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 3 -or (Test-Path -LiteralPath $reportPath)) {
        throw 'HOLD-safe production template was accepted as release evidence'
    }
}

function Write-HandoffSet(
    [string]$Directory,
    [string]$SourceCommit,
    [string]$ImageDigest
) {
    if (Test-Path -LiteralPath $Directory) { throw 'production handoff output already exists' }
    [IO.Directory]::CreateDirectory($Directory) | Out-Null
    $records = @()
    foreach ($entry in $templates.GetEnumerator()) {
        $templatePath = Join-Path $templateRoot $entry.Value
        $item = Get-Item -LiteralPath $templatePath -Force -ErrorAction Stop
        if ($item.PSIsContainer -or $null -ne $item.LinkType -or
            $item.Length -le 0 -or $item.Length -gt 1MB) {
            throw 'production handoff template is not a bounded regular file'
        }
        $document = Get-Content -Raw -LiteralPath $item.FullName | ConvertFrom-Json -Depth 64
        Set-BoundIdentity $document $SourceCommit $ImageDigest
        Assert-BoundIdentity $document $SourceCommit $ImageDigest
        $relative = $outputNames[$entry.Key]
        $outputPath = Join-Path $Directory $relative
        Write-CanonicalJson $document $outputPath
        $records += [ordered]@{
            id = $entry.Key
            state = 'hold'
            relative_path = $relative
            sha256 = 'sha256:' + (Get-FileHash -LiteralPath $outputPath -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    }

    $ogc = Get-Content -Raw -LiteralPath (Join-Path $Directory $outputNames['ogc-cite']) |
        ConvertFrom-Json -Depth 32
    if (@($ogc.reports).Count -ne 7 -or
        @($ogc.reports | Where-Object { [uint64]$_.bytes -ne 0 }).Count -ne 0) {
        throw 'OGC handoff template is not HOLD-safe'
    }
    Invoke-HoldGate 'production-distributed-gate' `
        (Join-Path $Directory $outputNames['production-distributed']) $Directory
    Invoke-HoldGate 'oci-runtime-gate' `
        (Join-Path $Directory $outputNames['production-oci']) $Directory
    Invoke-HoldGate 'production-rollout-gate' `
        (Join-Path $Directory $outputNames['production-rollout']) $Directory
    Invoke-HoldGate 'migration-recovery-gate' `
        (Join-Path $Directory $outputNames['migration-recovery']) $Directory

    Write-CanonicalJson ([ordered]@{
            schema_version = 1
            release_evidence = $false
            source_revision = $SourceCommit
            candidate_image_digest = $ImageDigest
            inputs = @($records)
        }) (Join-Path $Directory 'handoff-manifest.json')
    $ogcStatement = Get-Content -Raw -LiteralPath (
        Join-Path $Directory $outputNames['ogc-cite-runner-statement']) |
        ConvertFrom-Json -Depth 32
    $ogcReports = @($ogc.reports) | ConvertTo-Json -Depth 16 -Compress
    $statementReports = @($ogcStatement.reports) | ConvertTo-Json -Depth 16 -Compress
    if ($ogc.schema_version -ne 3 -or $ogcStatement.schema_version -ne 2 -or
        [string]$ogc.suite_policy_sha256 -cne $suitePolicyDigest -or
        [string]$ogc.teamengine_version -cne [string]$suitePolicy.teamengine.version -or
        [string]$ogc.teamengine_commit -cne [string]$suitePolicy.teamengine.commit -or
        [string]$ogcStatement.suite_policy_sha256 -cne [string]$ogc.suite_policy_sha256 -or
        [string]$ogcStatement.teamengine_version -cne [string]$ogc.teamengine_version -or
        [string]$ogcStatement.teamengine_commit -cne [string]$ogc.teamengine_commit -or
        [string]$ogcStatement.runner_environment_digest -cne [string]$ogc.runner_environment_digest -or
        [string]$ogcStatement.runner_identity_digest -cne
            [string]$ogc.runner_attestation.runner_identity_digest -or
        $statementReports -cne $ogcReports) {
        throw 'OGC handoff runner statement differs from its manifest'
    }
    if (@(Get-ChildItem -LiteralPath $Directory -File -Force).Count -ne 7) {
        throw 'production handoff file inventory is invalid'
    }
    $verification = @(& (Join-Path $PSScriptRoot `
                'test-production-release-handoff-integrity.ps1') `
            -HandoffDirectory $Directory)
    if ($LASTEXITCODE -ne 0 -or
        $verification -notcontains 'PRODUCTION_RELEASE_HANDOFF_INTEGRITY_GATE=HOLD') {
        throw 'independent production handoff integrity verification failed'
    }
}

if ($SelfTest) {
    $root = Join-Path ([IO.Path]::GetTempPath()) `
        ("tastegeo-production-handoff-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    $secondRoot = "$root-second"
    try {
        Write-HandoffSet $root ('a' * 40) ('sha256:' + ('b' * 64))
        Write-HandoffSet $secondRoot ('a' * 40) ('sha256:' + ('b' * 64))
        $manifest = Get-Content -Raw -LiteralPath (Join-Path $root 'handoff-manifest.json') |
            ConvertFrom-Json -Depth 32
        if ($manifest.release_evidence -ne $false -or @($manifest.inputs).Count -ne 6 -or
            @($manifest.inputs | Where-Object state -ne 'hold').Count -ne 0) {
            throw 'production handoff manifest is invalid'
        }
        foreach ($file in Get-ChildItem -LiteralPath $root -File | Sort-Object Name) {
            $second = Join-Path $secondRoot $file.Name
            if (-not (Test-Path -LiteralPath $second -PathType Leaf) -or
                (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash -cne
                    (Get-FileHash -LiteralPath $second -Algorithm SHA256).Hash) {
                throw 'production handoff output is not deterministic'
            }
        }
        Add-Content -LiteralPath (Join-Path $root 'oci-runtime-input.json') `
            -Value ' ' -NoNewline
        $mutationRejected = $false
        try {
            & (Join-Path $PSScriptRoot 'test-production-release-handoff-integrity.ps1') `
                -HandoffDirectory $root 2>&1 | Out-Null
        } catch {
            $mutationRejected = $true
        }
        if (-not $mutationRejected) { throw 'production handoff accepted input mutation' }

        $secondManifestPath = Join-Path $secondRoot 'handoff-manifest.json'
        $secondManifestBytes = [IO.File]::ReadAllBytes($secondManifestPath)
        $duplicateManifest = [Text.UTF8Encoding]::new($false, $true).GetString(
            $secondManifestBytes).Replace(
            '"schema_version": 1,', '"schema_version": 1,"schema_version": 1,')
        if ($duplicateManifest -notmatch '"schema_version": 1,"schema_version": 1,') {
            throw 'production handoff duplicate-key mutation was not created'
        }
        [IO.File]::WriteAllText($secondManifestPath, $duplicateManifest,
            [Text.UTF8Encoding]::new($false))
        $duplicateRejected = $false
        try {
            & (Join-Path $PSScriptRoot 'test-production-release-handoff-integrity.ps1') `
                -HandoffDirectory $secondRoot 2>&1 | Out-Null
        } catch {
            $duplicateRejected = $true
        }
        if (-not $duplicateRejected) { throw 'production handoff accepted duplicate JSON keys' }

        [IO.File]::WriteAllBytes($secondManifestPath, $secondManifestBytes)
        $unexpectedPath = Join-Path $secondRoot 'unexpected.json'
        [IO.File]::WriteAllText($unexpectedPath, '{}', [Text.UTF8Encoding]::new($false))
        $inventoryRejected = $false
        try {
            & (Join-Path $PSScriptRoot 'test-production-release-handoff-integrity.ps1') `
                -HandoffDirectory $secondRoot 2>&1 | Out-Null
        } catch {
            $inventoryRejected = $true
        }
        if (-not $inventoryRejected) { throw 'production handoff accepted an extra file' }
        [IO.File]::Delete($unexpectedPath)

        $statementPath = Join-Path $secondRoot 'ogc-cite-execution-statement.json'
        $statementBytes = [IO.File]::ReadAllBytes($statementPath)
        $statement = Get-Content -Raw -LiteralPath $statementPath |
            ConvertFrom-Json -Depth 32
        $statement.reports[0].suite_id = 'suite-relabelled'
        Write-CanonicalJson $statement $statementPath
        $secondManifest = Get-Content -Raw -LiteralPath $secondManifestPath |
            ConvertFrom-Json -Depth 32
        ($secondManifest.inputs | Where-Object id -eq 'ogc-cite-runner-statement').sha256 =
            'sha256:' + (Get-FileHash -LiteralPath $statementPath -Algorithm SHA256).Hash.ToLowerInvariant()
        Write-CanonicalJson $secondManifest $secondManifestPath
        $statementDriftRejected = $false
        try {
            & (Join-Path $PSScriptRoot 'test-production-release-handoff-integrity.ps1') `
                -HandoffDirectory $secondRoot 2>&1 | Out-Null
        } catch {
            $statementDriftRejected = $true
        }
        if (-not $statementDriftRejected) {
            throw 'production handoff accepted OGC runner statement drift'
        }
        [IO.File]::WriteAllBytes($statementPath, $statementBytes)
        [IO.File]::WriteAllBytes($secondManifestPath, $secondManifestBytes)

        $ogcPath = Join-Path $secondRoot 'ogc-cite-evidence.json'
        $ogcBytes = [IO.File]::ReadAllBytes($ogcPath)
        $statementBytes = [IO.File]::ReadAllBytes($statementPath)
        $ogc = Get-Content -Raw -LiteralPath $ogcPath | ConvertFrom-Json -Depth 32
        $statement = Get-Content -Raw -LiteralPath $statementPath | ConvertFrom-Json -Depth 32
        $ogc.suite_policy_sha256 = 'sha256:' + ('f' * 64)
        $statement.suite_policy_sha256 = 'sha256:' + ('f' * 64)
        Write-CanonicalJson $ogc $ogcPath
        Write-CanonicalJson $statement $statementPath
        $secondManifest = Get-Content -Raw -LiteralPath $secondManifestPath |
            ConvertFrom-Json -Depth 32
        ($secondManifest.inputs | Where-Object id -eq 'ogc-cite').sha256 =
            'sha256:' + (Get-FileHash -LiteralPath $ogcPath -Algorithm SHA256).Hash.ToLowerInvariant()
        ($secondManifest.inputs | Where-Object id -eq 'ogc-cite-runner-statement').sha256 =
            'sha256:' + (Get-FileHash -LiteralPath $statementPath -Algorithm SHA256).Hash.ToLowerInvariant()
        Write-CanonicalJson $secondManifest $secondManifestPath
        $suitePolicyDriftRejected = $false
        try {
            & (Join-Path $PSScriptRoot 'test-production-release-handoff-integrity.ps1') `
                -HandoffDirectory $secondRoot 2>&1 | Out-Null
        } catch {
            $suitePolicyDriftRejected = $true
        }
        if (-not $suitePolicyDriftRejected) {
            throw 'production handoff accepted OGC suite policy drift'
        }
        [IO.File]::WriteAllBytes($ogcPath, $ogcBytes)
        [IO.File]::WriteAllBytes($statementPath, $statementBytes)
        [IO.File]::WriteAllBytes($secondManifestPath, $secondManifestBytes)

        $ociPath = Join-Path $secondRoot 'oci-runtime-input.json'
        $oci = Get-Content -Raw -LiteralPath $ociPath | ConvertFrom-Json -Depth 64
        $oci.policy.expected_source_revision = 'c' * 40
        $oci.evidence.source_revision = 'c' * 40
        Write-CanonicalJson $oci $ociPath
        $secondManifest = Get-Content -Raw -LiteralPath $secondManifestPath |
            ConvertFrom-Json -Depth 32
        ($secondManifest.inputs | Where-Object id -eq 'production-oci').sha256 =
            'sha256:' + (Get-FileHash -LiteralPath $ociPath -Algorithm SHA256).Hash.ToLowerInvariant()
        Write-CanonicalJson $secondManifest $secondManifestPath
        $identityRejected = $false
        try {
            & (Join-Path $PSScriptRoot 'test-production-release-handoff-integrity.ps1') `
                -HandoffDirectory $secondRoot 2>&1 | Out-Null
        } catch {
            $identityRejected = $true
        }
        if (-not $identityRejected) { throw 'production handoff accepted identity drift' }

        $overwriteRejected = $false
        try { Write-HandoffSet $root ('a' * 40) ('sha256:' + ('b' * 64)) } catch {
            $overwriteRejected = $true
        }
        if (-not $overwriteRejected) { throw 'production handoff accepted overwrite' }

        $publicOverwriteRejected = $false
        try { Assert-NewOutputTarget $root $rust | Out-Null } catch {
            $publicOverwriteRejected = $true
        }
        if (-not $publicOverwriteRejected) {
            throw 'production handoff public output accepted overwrite'
        }
    } finally {
        if (Test-Path -LiteralPath $root) { [IO.Directory]::Delete($root, $true) }
        if (Test-Path -LiteralPath $secondRoot) { [IO.Directory]::Delete($secondRoot, $true) }
    }
    Write-Output 'PRODUCTION_RELEASE_INPUT_PREPARER_FILE_COUNT=7'
    Write-Output 'PRODUCTION_RELEASE_HANDOFF_MUTATION_SELF_TEST=PASS'
    Write-Output 'PRODUCTION_RELEASE_HANDOFF_DUPLICATE_KEY_SELF_TEST=PASS'
    Write-Output 'PRODUCTION_RELEASE_HANDOFF_INVENTORY_SELF_TEST=PASS'
    Write-Output 'PRODUCTION_RELEASE_HANDOFF_IDENTITY_SELF_TEST=PASS'
    Write-Output 'PRODUCTION_RELEASE_HANDOFF_OGC_STATEMENT_SELF_TEST=PASS'
    Write-Output 'PRODUCTION_RELEASE_HANDOFF_OGC_SUITE_POLICY_SELF_TEST=PASS'
    Write-Output 'PRODUCTION_RELEASE_HANDOFF_PUBLIC_OVERWRITE_SELF_TEST=PASS'
    Write-Output 'PRODUCTION_RELEASE_INPUT_PREPARER_SELF_TEST=PASS'
    exit 0
}

if ([string]::IsNullOrWhiteSpace($ExpectedSourceCommit) -or
    [string]::IsNullOrWhiteSpace($CandidateImageDigest) -or
    [string]::IsNullOrWhiteSpace($OutputDirectory)) {
    throw 'production handoff arguments are incomplete'
}
$head = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
$status = (& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedSourceCommit -or
    -not [string]::IsNullOrWhiteSpace($status)) {
    throw 'production handoff requires the exact clean Rust source revision'
}
$output = Assert-NewOutputTarget $OutputDirectory $rust
$parent = Split-Path -Parent $output
$staging = Join-Path $parent ((Split-Path -Leaf $output) + ".staging-$PID")
try {
    Write-HandoffSet $staging $ExpectedSourceCommit $CandidateImageDigest
    Move-Item -LiteralPath $staging -Destination $output
    Write-Output 'PRODUCTION_RELEASE_INPUT_PREPARER_FILE_COUNT=7'
    Write-Output 'PRODUCTION_RELEASE_INPUT_PREPARER_GATE=HOLD'
} catch {
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
    throw
}
