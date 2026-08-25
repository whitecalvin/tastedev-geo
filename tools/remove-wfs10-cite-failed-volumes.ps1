param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [ValidatePattern('^[a-z][a-z0-9_-]{2,62}$')]
    [string]$ProjectName = 'tastegeo-wfs10-cite',
    [ValidateRange(2, 2)] [int]$ExpectedVolumeCount = 2,
    [ValidateRange(1, 999)] [int]$AttemptNumber = 1,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$runtime = Join-Path $projectRoot '.runtime'

function Get-Setting([string]$Name) {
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

function Read-BoundedJson([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or
        $item.Length -le 0 -or $item.Length -gt 64KB) {
        throw 'failed Apply record is not a bounded regular file'
    }
    Get-Content -LiteralPath $item.FullName -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
}

function Get-AttemptRecordSuffix([int]$Number) {
    if ($Number -eq 1) { return '' }
    return "-$Number"
}

function Assert-FailureRecords([object]$Attempt, [object]$Result, [string]$Project,
    [int]$ExpectedAttempt) {
    $legacy = $null -ne $Attempt.PSObject.Properties['schema_version']
    if ($legacy) {
        if ($ExpectedAttempt -ne 1 -or $Attempt.schema_version -ne 1 -or
            [string]$Attempt.project -cne $Project -or
            [string]$Attempt.operation -cne 'isolated-apply' -or
            $Attempt.attempt -ne $ExpectedAttempt -or $Result.schema_version -ne 1 -or
            $Result.attempt -ne $ExpectedAttempt -or $Result.exit_code -eq 0) {
            throw 'legacy failed Apply records do not match the requested attempt'
        }
        $startedText = [string]$Attempt.started_at_utc
        $finishedText = [string]$Result.finished_at_utc
    } else {
        $attemptProject = $Attempt.PSObject.Properties['project']
        $resultProject = $Result.PSObject.Properties['project']
        if ([string]$Attempt.schema -cne 'tastegeo.wfs10-cite.apply-attempt.v1' -or
            [string]$Result.schema -cne 'tastegeo.wfs10-cite.apply-result.v1' -or
            [string]$Attempt.operation -cne 'isolated-wfs10-cite-launcher-apply' -or
            [string]$Result.operation -cne 'isolated-wfs10-cite-launcher-apply' -or
            $Attempt.attempt -ne $ExpectedAttempt -or $Result.attempt -ne $ExpectedAttempt -or
            $Result.exit_code -eq 0 -or
            ($null -ne $attemptProject -and [string]$attemptProject.Value -cne $Project) -or
            ($null -ne $resultProject -and [string]$resultProject.Value -cne $Project) -or
            ($ExpectedAttempt -ne 2 -and
                ($null -eq $attemptProject -or $null -eq $resultProject))) {
            throw 'failed Apply records do not match the requested isolated attempt'
        }
        $startedText = [string]$Attempt.started_at
        $finishedText = [string]$Result.finished_at
    }
    $started = [DateTimeOffset]::Parse($startedText)
    $finished = [DateTimeOffset]::Parse($finishedText)
    if ($finished -lt $started) { throw 'failed Apply record chronology is invalid' }
}

function Assert-ExactLogicalSet([string[]]$Actual, [string[]]$Expected) {
    $left = @($Actual | Sort-Object -Unique)
    $right = @($Expected | Sort-Object -Unique)
    if ($left.Count -ne $right.Count -or
        @(Compare-Object $left $right -SyncWindow 0).Count -ne 0) {
        throw 'failed isolated volume logical set differs from Compose'
    }
}

function Assert-ExplicitApply([bool]$Requested) {
    if (-not $Requested) { throw 'explicit failed-volume cleanup Apply approval is required' }
}

function Write-NewJson([string]$Path, [object]$Value) {
    $body = $Value | ConvertTo-Json -Compress
    $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew,
        [IO.FileAccess]::Write, [IO.FileShare]::None)
    try {
        $bytes = [Text.Encoding]::UTF8.GetBytes($body)
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    } finally { $stream.Dispose() }
}

function Invoke-SelfTest {
    $attempt = [pscustomobject]@{
        schema_version = 1
        project = 'tastegeo-wfs10-selftest'
        operation = 'isolated-apply'
        attempt = 1
        started_at_utc = '2026-01-01T00:00:00Z'
    }
    $result = [pscustomobject]@{
        schema_version = 1
        attempt = 1
        exit_code = 1
        finished_at_utc = '2026-01-01T00:01:00Z'
    }
    Assert-FailureRecords $attempt $result 'tastegeo-wfs10-selftest' 1
    $recordRejected = $false
    $result.exit_code = 0
    try { Assert-FailureRecords $attempt $result 'tastegeo-wfs10-selftest' 1 } catch {
        $recordRejected = $true
    }
    if (-not $recordRejected) { throw 'cleanup accepted a successful Apply result' }
    Write-Output 'WFS10_CITE_CLEANUP_FAILURE_RECORD_SELF_TEST=PASS'

    $attempt2 = [pscustomobject]@{
        schema = 'tastegeo.wfs10-cite.apply-attempt.v1'
        operation = 'isolated-wfs10-cite-launcher-apply'
        attempt = 2
        started_at = '2026-01-01T00:00:00Z'
    }
    $result2 = [pscustomobject]@{
        schema = 'tastegeo.wfs10-cite.apply-result.v1'
        operation = 'isolated-wfs10-cite-launcher-apply'
        attempt = 2
        exit_code = 1
        finished_at = '2026-01-01T00:01:00Z'
    }
    Assert-FailureRecords $attempt2 $result2 'tastegeo-wfs10-selftest' 2
    $indexRejected = $false
    try { Assert-FailureRecords $attempt2 $result2 'tastegeo-wfs10-selftest' 1 } catch {
        $indexRejected = $true
    }
    if (-not $indexRejected) { throw 'cleanup accepted records from another attempt index' }
    $unboundRejected = $false
    $attempt2.attempt = 3
    $result2.attempt = 3
    try { Assert-FailureRecords $attempt2 $result2 'tastegeo-wfs10-selftest' 3 } catch {
        $unboundRejected = $true
    }
    if (-not $unboundRejected) { throw 'cleanup accepted an unbound future attempt record' }
    $attempt2 | Add-Member -NotePropertyName project -NotePropertyValue 'tastegeo-wfs10-selftest'
    $result2 | Add-Member -NotePropertyName project -NotePropertyValue 'tastegeo-wfs10-selftest'
    Assert-FailureRecords $attempt2 $result2 'tastegeo-wfs10-selftest' 3
    Write-Output 'WFS10_CITE_CLEANUP_ATTEMPT_INDEX_SELF_TEST=PASS'

    Assert-ExactLogicalSet @('data', 'logs') @('logs', 'data')
    $setRejected = $false
    try { Assert-ExactLogicalSet @('data') @('data', 'logs') } catch { $setRejected = $true }
    if (-not $setRejected) { throw 'cleanup accepted a truncated volume set' }
    Write-Output 'WFS10_CITE_CLEANUP_VOLUME_SET_SELF_TEST=PASS'

    $applyRejected = $false
    try { Assert-ExplicitApply $false } catch { $applyRejected = $true }
    if (-not $applyRejected) { throw 'cleanup accepted omitted Apply approval' }
    Assert-ExplicitApply $true
    Write-Output 'WFS10_CITE_CLEANUP_EXPLICIT_APPLY_SELF_TEST=PASS'
    Write-Output 'WFS10_CITE_FAILED_VOLUME_CLEANUP_SELF_TEST=PASS'
}

if ($SelfTest) {
    Invoke-SelfTest
    exit 0
}
if (-not (Test-Path -LiteralPath $EnvFile -PathType Leaf)) { throw 'environment file is missing' }
$suffix = Get-AttemptRecordSuffix $AttemptNumber
$attemptPath = Join-Path $runtime "wfs10-cite-apply-attempt$suffix.json"
$resultPath = Join-Path $runtime "wfs10-cite-apply-result$suffix.json"
$attempt = Read-BoundedJson $attemptPath
$result = Read-BoundedJson $resultPath
Assert-FailureRecords $attempt $result $ProjectName $AttemptNumber

$containers = @(docker ps -a --filter "label=com.docker.compose.project=$ProjectName" `
    --format '{{.ID}}' 2>$null)
$networks = @(docker network ls --filter "label=com.docker.compose.project=$ProjectName" `
    --format '{{.ID}}' 2>$null)
if ($containers.Count -ne 0 -or $networks.Count -ne 0) {
    throw 'failed isolated project still has containers or networks'
}

$source = Get-Setting 'GEOSERVER_SOURCE'
if ([string]::IsNullOrWhiteSpace($source)) { throw 'GEOSERVER_SOURCE is missing' }
$citeRoot = Join-Path $source 'build/cite'
$baseCompose = Join-Path $citeRoot 'compose.yml'
$overrideCompose = Join-Path $citeRoot 'wfs10/compose.override.yml'
Push-Location $citeRoot
try {
    $configText = (& docker compose -p $ProjectName -f $baseCompose -f $overrideCompose `
            config --format json 2>$null | Out-String)
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($configText) -or
        $configText.Length -gt 16MB) {
        throw 'failed isolated Compose configuration could not be resolved'
    }
} finally { Pop-Location }
$config = $configText | ConvertFrom-Json -Depth 32
$expectedLogical = @($config.volumes.PSObject.Properties.Name | Sort-Object)
if ($expectedLogical.Count -ne $ExpectedVolumeCount) {
    throw 'Compose volume cardinality differs from the approved cleanup contract'
}

$volumeNames = @(docker volume ls --filter "label=com.docker.compose.project=$ProjectName" `
    --format '{{.Name}}' 2>$null)
if ($volumeNames.Count -ne $ExpectedVolumeCount) {
    throw 'failed isolated volume cardinality differs from the approved cleanup contract'
}
$actualLogical = [Collections.Generic.List[string]]::new()
foreach ($name in $volumeNames) {
    $inspection = @(& docker volume inspect $name 2>$null | ConvertFrom-Json)
    if ($LASTEXITCODE -ne 0 -or $inspection.Count -ne 1 -or
        [string]$inspection[0].Labels.'com.docker.compose.project' -cne $ProjectName) {
        throw 'failed isolated volume identity is invalid'
    }
    $logical = [string]$inspection[0].Labels.'com.docker.compose.volume'
    if ([string]::IsNullOrWhiteSpace($logical)) { throw 'failed isolated volume label is missing' }
    $actualLogical.Add($logical)
    $users = @(docker ps -a --filter "volume=$name" --format '{{.ID}}' 2>$null)
    if ($users.Count -ne 0) { throw 'failed isolated volume is still in use' }
}
Assert-ExactLogicalSet $actualLogical.ToArray() $expectedLogical

Write-Output "WFS10_CITE_FAILED_VOLUME_COUNT=$($volumeNames.Count)"
Write-Output 'WFS10_CITE_FAILED_VOLUME_IN_USE_COUNT=0'
Write-Output "WFS10_CITE_FAILED_VOLUME_ATTEMPT_NUMBER=$AttemptNumber"
if (-not $Apply) {
    Write-Output 'WFS10_CITE_FAILED_VOLUME_CLEANUP_APPLY_REQUIRED=True'
    Write-Output 'WFS10_CITE_FAILED_VOLUME_CLEANUP_GATE=HOLD'
    exit 3
}
Assert-ExplicitApply $true
$cleanupAttempt = Join-Path $runtime "wfs10-cite-volume-cleanup-attempt$suffix.json"
$cleanupResult = Join-Path $runtime "wfs10-cite-volume-cleanup-result$suffix.json"
Write-NewJson $cleanupAttempt ([ordered]@{
        schema_version = 1
        project = $ProjectName
        attempt = $AttemptNumber
        expected_volume_count = $ExpectedVolumeCount
        started_at_utc = [DateTime]::UtcNow.ToString('o')
    })
$removeOutput = (& docker volume rm $volumeNames 2>&1 | Out-String)
$removeExit = $LASTEXITCODE
$null = $removeOutput
Write-NewJson $cleanupResult ([ordered]@{
        schema_version = 1
        attempt = $AttemptNumber
        expected_volume_count = $ExpectedVolumeCount
        exit_code = $removeExit
        finished_at_utc = [DateTime]::UtcNow.ToString('o')
    })
if ($removeExit -ne 0) { throw 'failed isolated volume cleanup did not complete' }
$remaining = @(docker volume ls --filter "label=com.docker.compose.project=$ProjectName" `
    --format '{{.Name}}' 2>$null)
if ($remaining.Count -ne 0) { throw 'failed isolated volume cleanup left project volumes' }
Write-Output 'WFS10_CITE_FAILED_VOLUME_REMOVED_COUNT=2'
Write-Output 'WFS10_CITE_FAILED_VOLUME_CLEANUP_GATE=PASS'
