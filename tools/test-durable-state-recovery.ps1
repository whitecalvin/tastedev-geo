param(
    [ValidateRange(1024, 65535)][int]$Port = 18095,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 120,
    [ValidateRange(5, 120)][int]$RequestTimeoutSeconds = 120,
    [ValidateRange(5, 120)][int]$FailureTimeoutSeconds = 120,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root
$evidence = Join-Path $root 'target\fault-recovery\durable-state'

function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [Regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                return $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    return $null
}

foreach ($name in 'GEOSERVER_DATA_DIR','POSTGIS_URL') {
    $value = Get-Setting $name
    if ([string]::IsNullOrWhiteSpace($value)) { throw "$name is missing" }
    [Environment]::SetEnvironmentVariable($name, $value, 'Process')
}

& cargo build --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-server --quiet
if ($LASTEXITCODE -ne 0) { throw 'durable state recovery build failed' }

$candidateBase = "http://127.0.0.1:$Port"
$temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar)
$scenarioRoot = [IO.Path]::GetFullPath((Join-Path $temporaryBase ("geoserver-rs-state-recovery-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))))
$dataDirRoot = [IO.Path]::GetFullPath((Get-Setting 'GEOSERVER_DATA_DIR')).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar)
$separator = [IO.Path]::DirectorySeparatorChar
if (-not $scenarioRoot.StartsWith("$temporaryBase$separator", [StringComparison]::OrdinalIgnoreCase) -or
    $scenarioRoot.StartsWith("$dataDirRoot$separator", [StringComparison]::OrdinalIgnoreCase)) {
    throw 'temporary state root is outside the isolated boundary'
}
$sourceRoot = Join-Path $scenarioRoot 'source'
$restoreRoot = Join-Path $scenarioRoot 'restore'
New-Item -ItemType Directory -Path $sourceRoot,$restoreRoot | Out-Null
$sourceState = Join-Path $sourceRoot 'runtime.json'
$restoreState = Join-Path $restoreRoot 'runtime.json'
$restoreBackup = "$restoreState.bak"
$readerCredential = [Guid]::NewGuid().ToString('N') + [Guid]::NewGuid().ToString('N')
$adminCredential = [Guid]::NewGuid().ToString('N') + [Guid]::NewGuid().ToString('N')
$adminHeaders = @{ Authorization = "Bearer $adminCredential" }

function New-CandidateStartInfo([string]$StatePath) {
    $start = [Diagnostics.ProcessStartInfo]::new()
    Reset-OwnedCandidateEnvironment $start
    $start.FileName = Join-Path $rust 'target\debug\tastegeo-server.exe'
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$Port"
    $start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "$candidateBase/ows"
    $start.Environment['GEOSERVER_RS_STATE_PATH'] = $StatePath
    $start.Environment['GEOSERVER_RS_BEARER_TOKEN'] = $readerCredential
    $start.Environment['GEOSERVER_RS_ADMIN_BEARER_TOKEN'] = $adminCredential
    return $start
}

function Start-OwnedCandidate([string]$StatePath) {
    $candidateProcess = [Diagnostics.Process]::new()
    $candidateProcess.StartInfo = New-CandidateStartInfo $StatePath
    if (-not $candidateProcess.Start()) { throw 'candidate process start failed' }
    return $candidateProcess
}

function Wait-CandidateReady([Diagnostics.Process]$CandidateProcess) {
    $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($CandidateProcess.HasExited) { throw 'candidate exited before readiness' }
        try {
            $response = Invoke-WebRequest -Uri "$candidateBase/health/ready" -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$response.StatusCode -eq 200) { return }
        } catch { }
        Start-Sleep -Milliseconds 100
    }
    throw 'candidate readiness timeout'
}

function Stop-OwnedCandidate([Diagnostics.Process]$CandidateProcess) {
    if ($null -ne $CandidateProcess -and -not $CandidateProcess.HasExited) {
        Stop-Process -Id $CandidateProcess.Id -Force
        $CandidateProcess.WaitForExit()
    }
}

function Add-Workspace([string]$Name) {
    $body = @{ workspace = @{ name = $Name } } | ConvertTo-Json -Compress
    $response = Invoke-WebRequest -Uri "$candidateBase/rest/workspaces.json" -Method Post -Headers $adminHeaders -ContentType 'application/json' -Body $body -TimeoutSec $RequestTimeoutSeconds -SkipHttpErrorCheck
    if ([int]$response.StatusCode -ne 201) { throw 'durable workspace creation failed' }
}

function Get-WorkspaceStatus([string]$Name) {
    $response = Invoke-WebRequest -Uri "$candidateBase/rest/workspaces/$Name.json" -Headers $adminHeaders -TimeoutSec $RequestTimeoutSeconds -SkipHttpErrorCheck
    return [int]$response.StatusCode
}

$process = $null
try {
    $process = Start-OwnedCandidate $sourceState
    Wait-CandidateReady $process
    Add-Workspace 'recovery-base'
    Add-Workspace 'recovery-newer'
    Stop-OwnedCandidate $process
    $process = $null
    if (-not (Test-Path -LiteralPath $sourceState -PathType Leaf) -or -not (Test-Path -LiteralPath "$sourceState.bak" -PathType Leaf)) {
        throw 'durable primary/backup pair was not created'
    }

    Copy-Item -LiteralPath $sourceState -Destination $restoreState
    Copy-Item -LiteralPath "$sourceState.bak" -Destination $restoreBackup
    $process = Start-OwnedCandidate $restoreState
    Wait-CandidateReady $process
    if ((Get-WorkspaceStatus 'recovery-base') -ne 200 -or (Get-WorkspaceStatus 'recovery-newer') -ne 200) {
        throw 'isolated restored state did not preserve catalog data'
    }
    Stop-OwnedCandidate $process
    $process = $null

    [IO.File]::WriteAllBytes($restoreState, [byte[]](0x7b))
    $recoveryWatch = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-OwnedCandidate $restoreState
    Wait-CandidateReady $process
    $recoveryWatch.Stop()
    if ((Get-WorkspaceStatus 'recovery-base') -ne 200 -or (Get-WorkspaceStatus 'recovery-newer') -ne 404) {
        throw 'last-known-good recovery did not restore the expected catalog boundary'
    }
    Stop-OwnedCandidate $process
    $process = $null

    [IO.File]::WriteAllBytes($restoreState, [byte[]](0x7b))
    [IO.File]::WriteAllBytes($restoreBackup, [byte[]](0x7b))
    $process = Start-OwnedCandidate $restoreState
    $failureDeadline = [DateTime]::UtcNow.AddSeconds($FailureTimeoutSeconds)
    while (-not $process.HasExited -and [DateTime]::UtcNow -lt $failureDeadline) {
        Start-Sleep -Milliseconds 100
    }
    if (-not $process.HasExited) { throw 'candidate did not fail closed with corrupt primary and backup' }
    $doubleCorruptionRejected = $true
    $process = $null

    [uint64]$recoveryMicroseconds = [Math]::Ceiling([double]$recoveryWatch.ElapsedTicks * 1000000.0 / [Diagnostics.Stopwatch]::Frequency)
    New-Item -ItemType Directory -Path $evidence -Force | Out-Null
    [ordered]@{
        schema_version = 1
        release_evidence = $false
        scenario = 'isolated-durable-state-restore-and-corruption'
        primary_and_backup_restored = $true
        restored_integrity_preserved = $true
        primary_corruption_recovered = $true
        recovery_microseconds = $recoveryMicroseconds
        last_known_good_boundary_preserved = $true
        double_corruption_rejected = $doubleCorruptionRejected
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $evidence 'summary.json') -Encoding utf8
    Write-Output 'DURABLE_STATE_RECOVERY_GATE=PASS'
    Write-Output 'DURABLE_STATE_SCENARIO_COUNT=3'
} finally {
    Stop-OwnedCandidate $process
    $readerCredential = $null
    $adminCredential = $null
    $adminHeaders = $null
    if (Test-Path -LiteralPath $scenarioRoot -PathType Container) {
        $resolvedScenarioRoot = (Resolve-Path -LiteralPath $scenarioRoot).Path
        if (-not $resolvedScenarioRoot.StartsWith("$temporaryBase$separator", [StringComparison]::OrdinalIgnoreCase)) {
            throw 'refusing to clean state outside the isolated temporary boundary'
        }
        Remove-Item -LiteralPath $resolvedScenarioRoot -Recurse -Force
    }
}
