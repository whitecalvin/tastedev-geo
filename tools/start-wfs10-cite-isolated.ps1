param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [ValidatePattern('^[a-z][a-z0-9_-]{2,62}$')]
    [string]$ProjectName = 'tastegeo-wfs10-cite',
    [int]$AttemptNumber = 0,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$startServices = @('postgres', 'geoserver')
$projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$runtime = Join-Path $projectRoot '.runtime'

function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and
                (($value[0] -eq '"' -and $value[-1] -eq '"') -or
                ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                $value = $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    return $null
}

function Assert-ExplicitApply([bool]$Requested) {
    if (-not $Requested) { throw 'explicit Apply approval is required' }
}

function Assert-AttemptNumber([int]$Number, [bool]$Applying) {
    if ($Applying -and ($Number -lt 1 -or $Number -gt 999)) {
        throw 'Apply requires an explicit attempt number from 1 through 999'
    }
    if (-not $Applying -and $Number -ne 0) {
        throw 'attempt number is accepted only with Apply'
    }
}

function Get-AttemptRecordSuffix([int]$Number) {
    if ($Number -eq 1) { return '' }
    return "-$Number"
}

function Write-NewJson([string]$Path, [object]$Value) {
    $body = $Value | ConvertTo-Json -Compress
    $bytes = [Text.Encoding]::UTF8.GetBytes($body)
    if ($bytes.Length -le 0 -or $bytes.Length -gt 16KB) {
        throw 'isolated Apply evidence is not bounded'
    }
    $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew,
        [IO.FileAccess]::Write, [IO.FileShare]::None)
    try {
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    } finally { $stream.Dispose() }
}

function Assert-StartServiceScope([string[]]$Services) {
    if ($Services.Count -ne 2 -or $Services[0] -cne 'postgres' -or
        $Services[1] -cne 'geoserver') {
        throw 'isolated start service scope is invalid'
    }
}

function Assert-FailureCleanupScope([string[]]$Arguments) {
    if ($Arguments.Count -ne 2 -or $Arguments[0] -cne 'down' -or
        $Arguments[1] -cne '--remove-orphans') {
        throw 'isolated failure cleanup scope is invalid'
    }
}

function Get-ComposeStartFailureClass([AllowNull()][string]$Text) {
    if ([string]::IsNullOrEmpty($Text)) { return 'COMPOSE_START_FAILURE' }
    $sampleLimit = 64KB
    if ($Text.Length -gt $sampleLimit) {
        $half = [int]($sampleLimit / 2)
        $sample = $Text.Substring(0, $half) + "`n" + $Text.Substring($Text.Length - $half)
    } else {
        $sample = $Text
    }
    if ($sample -match '(?i)port is already allocated|address already in use|bind[^\r\n]{0,160}failed') {
        return 'PORT_BIND_CONFLICT'
    }
    if ($sample -match '(?i)context canceled|unexpected EOF|error during connect|docker daemon|engine[^\r\n]{0,80}(?:stopp|restart)|connection[^\r\n]{0,80}(?:closed|reset)|pipe[^\r\n]{0,80}docker') {
        return 'ENGINE_TRANSPORT_LOSS'
    }
    if ($sample -match '(?i)dependency failed to start|unhealthy|container[^\r\n]{0,80}exited|service[^\r\n]{0,80}(?:failed|stopped)') {
        return 'SERVICE_NOT_READY'
    }
    return 'COMPOSE_START_FAILURE'
}

function Invoke-BoundedCleanup([string]$Project, [string]$Base, [string]$Override) {
    $cleanupOutput = (& docker compose -p $Project -f $Base -f $Override `
            down --remove-orphans 2>&1 | Out-String)
    $cleanupExit = $LASTEXITCODE
    $null = $cleanupOutput
    return $cleanupExit -eq 0
}

function Invoke-SelfTest {
    $rejected = $false
    try { Assert-ExplicitApply $false } catch { $rejected = $true }
    if (-not $rejected) { throw 'isolated launcher accepted omitted Apply approval' }
    Assert-ExplicitApply $true
    Write-Output 'WFS10_CITE_START_EXPLICIT_APPLY_SELF_TEST=PASS'
    Assert-AttemptNumber 3 $true
    $attemptRejected = $false
    try { Assert-AttemptNumber 0 $true } catch { $attemptRejected = $true }
    $nonApplyAttemptRejected = $false
    try { Assert-AttemptNumber 3 $false } catch { $nonApplyAttemptRejected = $true }
    if (-not $attemptRejected -or -not $nonApplyAttemptRejected -or
        (Get-AttemptRecordSuffix 1) -cne '' -or
        (Get-AttemptRecordSuffix 3) -cne '-3') {
        throw 'isolated launcher accepted invalid attempt evidence identity'
    }
    $tempEvidence = Join-Path ([IO.Path]::GetTempPath()) `
        ("tastegeo-wfs10-attempt-evidence-{0}.json" -f [guid]::NewGuid().ToString('N'))
    try {
        Write-NewJson $tempEvidence ([ordered]@{ schema = 'self-test'; attempt = 3 })
        $overwriteRejected = $false
        try { Write-NewJson $tempEvidence ([ordered]@{ schema = 'overwrite'; attempt = 3 }) } catch {
            $overwriteRejected = $true
        }
        if (-not $overwriteRejected) { throw 'isolated launcher overwrote attempt evidence' }
    } finally {
        Remove-Item -LiteralPath $tempEvidence -Force -ErrorAction SilentlyContinue
    }
    Write-Output 'WFS10_CITE_START_ATTEMPT_EVIDENCE_SELF_TEST=PASS'
    Assert-StartServiceScope @('postgres', 'geoserver')
    $serviceRejected = $false
    try { Assert-StartServiceScope @('postgres', 'geoserver', 'teamengine') } catch {
        $serviceRejected = $true
    }
    if (-not $serviceRejected) { throw 'isolated launcher accepted TEAM Engine in fixture start' }
    Write-Output 'WFS10_CITE_START_SERVICE_SCOPE_SELF_TEST=PASS'
    Assert-FailureCleanupScope @('down', '--remove-orphans')
    $cleanupRejected = $false
    try { Assert-FailureCleanupScope @('down', '--volumes') } catch { $cleanupRejected = $true }
    if (-not $cleanupRejected) { throw 'isolated launcher accepted volume deletion on failure' }
    Write-Output 'WFS10_CITE_START_FAILURE_CLEANUP_SELF_TEST=PASS'
    $failureCases = @(
        @('port is already allocated', 'PORT_BIND_CONFLICT'),
        @('context canceled', 'ENGINE_TRANSPORT_LOSS'),
        @('dependency failed to start: container is unhealthy', 'SERVICE_NOT_READY'),
        @('unclassified bounded failure', 'COMPOSE_START_FAILURE'),
        @('Authorization header synthetic-value; unexpected EOF', 'ENGINE_TRANSPORT_LOSS')
    )
    foreach ($case in $failureCases) {
        $actual = Get-ComposeStartFailureClass $case[0]
        if ($actual -cne $case[1] -or $actual -match 'synthetic-value') {
            throw 'isolated launcher failure classifier is not bounded and deterministic'
        }
    }
    $oversized = ('x' * 70000) + ' context canceled'
    if ((Get-ComposeStartFailureClass $oversized) -cne 'ENGINE_TRANSPORT_LOSS') {
        throw 'isolated launcher failure classifier omitted the bounded output tail'
    }
    Write-Output 'WFS10_CITE_START_FAILURE_CLASSIFIER_SELF_TEST=PASS'
    Write-Output 'WFS10_CITE_ISOLATED_START_SELF_TEST=PASS'
}

if ($SelfTest) {
    Invoke-SelfTest
    exit 0
}
Assert-AttemptNumber $AttemptNumber ([bool]$Apply)
Assert-StartServiceScope $startServices
$preflight = Join-Path $PSScriptRoot 'test-wfs10-cite-compose-preflight.ps1'
$preflightOutput = (& pwsh -NoProfile -File $preflight -EnvFile $EnvFile `
        -ProjectName $ProjectName 2>&1 | Out-String)
$preflightExit = $LASTEXITCODE
if ($preflightExit -ne 0 -or
    $preflightOutput -notmatch 'WFS10_CITE_COMPOSE_PREFLIGHT_GATE=PASS') {
    throw 'WFS 1.0 CITE zero-state preflight did not pass'
}
if (-not $Apply) {
    Write-Output 'WFS10_CITE_START_APPLY_REQUIRED=True'
    Write-Output 'WFS10_CITE_ISOLATED_START_GATE=HOLD'
    exit 3
}
Assert-ExplicitApply $true
$source = Get-Setting 'GEOSERVER_SOURCE'
if ([string]::IsNullOrWhiteSpace($source)) { throw 'GEOSERVER_SOURCE is missing' }
$citeRoot = Join-Path $source 'build/cite'
$baseCompose = Join-Path $citeRoot 'compose.yml'
$overrideCompose = Join-Path $citeRoot 'wfs10/compose.override.yml'

Push-Location $citeRoot
$started = $false
$attemptRecordCreated = $false
$attemptExit = 1
$attemptFailureClass = 'APPLY_EXECUTION_FAILURE'
$cleanupPerformed = $false
$attemptStarted = $null
$suffix = Get-AttemptRecordSuffix $AttemptNumber
$attemptPath = Join-Path $runtime "wfs10-cite-apply-attempt$suffix.json"
$resultPath = Join-Path $runtime "wfs10-cite-apply-result$suffix.json"
try {
    $imageText = (& docker compose -p $ProjectName -f $baseCompose -f $overrideCompose `
            config --format json 2>$null | Out-String)
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($imageText) -or
        $imageText.Length -gt 16MB) {
        throw 'isolated Compose image inventory could not be resolved'
    }
    try { $config = $imageText | ConvertFrom-Json -Depth 32 } catch {
        throw 'isolated Compose image inventory is not valid JSON'
    }
    $images = @($startServices | ForEach-Object {
            [string]$config.services.PSObject.Properties[$_].Value.image
        } | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | Sort-Object -Unique)
    if ($images.Count -lt 1 -or $images.Count -gt 2) {
        throw 'isolated Compose image inventory cardinality is invalid'
    }
    foreach ($image in $images) {
        & docker image inspect --format '{{.Id}}' $image 2>$null | Out-Null
        if ($LASTEXITCODE -ne 0) { throw 'an isolated Compose image is not present locally' }
    }
    $runtimeItem = Get-Item -LiteralPath $runtime -Force -ErrorAction Stop
    if (-not $runtimeItem.PSIsContainer -or $null -ne $runtimeItem.LinkType -or
        (Test-Path -LiteralPath $attemptPath) -or (Test-Path -LiteralPath $resultPath)) {
        throw 'isolated Apply evidence target is not a new bounded runtime path'
    }
    $attemptStarted = [DateTimeOffset]::UtcNow
    Write-NewJson $attemptPath ([ordered]@{
            schema = 'tastegeo.wfs10-cite.apply-attempt.v1'
            project = $ProjectName
            operation = 'isolated-wfs10-cite-launcher-apply'
            attempt = $AttemptNumber
            started_at = $attemptStarted.ToString('o')
        })
    $attemptRecordCreated = $true
    $startOutput = (& docker compose -p $ProjectName -f $baseCompose -f $overrideCompose `
            up -d --no-build --pull never --wait --wait-timeout 180 postgres geoserver `
            2>&1 | Out-String)
    $startExit = $LASTEXITCODE
    if ($startExit -ne 0) {
        $failureClass = Get-ComposeStartFailureClass $startOutput
        $attemptFailureClass = $failureClass
        Write-Output "WFS10_CITE_START_FAILURE_CLASS=$failureClass"
        $null = $startOutput
        $cleanupPerformed = $true
        if (-not (Invoke-BoundedCleanup $ProjectName $baseCompose $overrideCompose)) {
            throw 'isolated Compose start and bounded failure cleanup both failed'
        }
        throw 'isolated Compose start failed and was cleaned up without deleting volumes'
    }
    $null = $startOutput
    $started = $true
    $runningText = (& docker compose -p $ProjectName -f $baseCompose -f $overrideCompose `
            ps --status running --services 2>$null | Out-String)
    if ($LASTEXITCODE -ne 0) { throw 'isolated Compose running-service inspection failed' }
    $running = @($runningText -split '\r?\n' |
        Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | Sort-Object)
    $expected = @($startServices | Sort-Object)
    if ($running.Count -ne $expected.Count -or
        @(Compare-Object $running $expected -SyncWindow 0).Count -ne 0) {
        throw 'isolated Compose running service set differs from the approved scope'
    }
    $attemptExit = 0
    $attemptFailureClass = 'NONE'
} catch {
    if ($started) {
        $attemptFailureClass = 'POST_START_VALIDATION_FAILURE'
        $cleanupPerformed = $true
        if (-not (Invoke-BoundedCleanup $ProjectName $baseCompose $overrideCompose)) {
            throw 'isolated Compose post-start validation and bounded cleanup both failed'
        }
    }
    throw
} finally {
    if ($attemptRecordCreated) {
        Write-NewJson $resultPath ([ordered]@{
                schema = 'tastegeo.wfs10-cite.apply-result.v1'
                project = $ProjectName
                operation = 'isolated-wfs10-cite-launcher-apply'
                attempt = $AttemptNumber
                exit_code = $attemptExit
                failure_class = $attemptFailureClass
                cleanup_performed = $cleanupPerformed
                started_at = $attemptStarted.ToString('o')
                finished_at = [DateTimeOffset]::UtcNow.ToString('o')
            })
    }
    Pop-Location
}
Write-Output "WFS10_CITE_START_RUNNING_SERVICE_COUNT=$($startServices.Count)"
Write-Output 'WFS10_CITE_START_IMAGE_SOURCE=LOCAL_ONLY'
Write-Output 'WFS10_CITE_START_VOLUME_DELETION=False'
Write-Output 'WFS10_CITE_ISOLATED_START_GATE=PASS'
