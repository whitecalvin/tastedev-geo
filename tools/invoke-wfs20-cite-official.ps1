[CmdletBinding()]
param(
    [ValidateRange(1, 99)]
    [int]$AttemptNumber,
    [switch]$Apply,
    [switch]$SelfTest,
    [switch]$Wfs202ExecutionProfile
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repositoryRoot = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$runtimeRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRoot '.runtime'))

function Assert-ConfinedPath([string]$Root, [string]$Path, [string]$Label) {
    $prefix = [IO.Path]::GetFullPath($Root).TrimEnd(
        [IO.Path]::DirectorySeparatorChar
    ) + [IO.Path]::DirectorySeparatorChar
    $resolved = [IO.Path]::GetFullPath($Path)
    if (-not [IO.Path]::IsPathFullyQualified($resolved) -or
        -not $resolved.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw "$Label escaped its required root"
    }
    $resolved
}

function Get-RunnerPaths([int]$Number) {
    $attempt = [IO.Path]::GetFullPath(
        (Join-Path $runtimeRoot "wfs20-cite-attempt-$Number")
    )
    [pscustomobject]@{
        Attempt = $attempt
        Binary = Assert-ConfinedPath $attempt `
            (Join-Path $attempt 'candidate/bin/tastegeo-server.exe') 'candidate binary'
        SourcePreparation = Assert-ConfinedPath $attempt `
            (Join-Path $attempt 'runner-sources') 'runner sources'
        Environment = Assert-ConfinedPath $attempt `
            (Join-Path $attempt 'fixture/wfs20-candidate.env') 'candidate environment'
        Data = Assert-ConfinedPath $attempt `
            (Join-Path $attempt 'official-wfs20/data_dir') 'candidate data directory'
        History = Assert-ConfinedPath $attempt `
            (Join-Path $attempt 'official-wfs20/history/feature-history.json') `
            'candidate history'
        Cache = Assert-ConfinedPath $attempt `
            (Join-Path $attempt 'official-wfs20/cache') 'candidate cache'
        State = Assert-ConfinedPath $attempt `
            (Join-Path $attempt 'official-wfs20/state/runtime-state.json') 'candidate state'
        Evidence = Assert-ConfinedPath $attempt `
            (Join-Path $attempt 'candidate/evidence') 'candidate evidence'
        Output = Assert-ConfinedPath $runtimeRoot `
            (Join-Path $runtimeRoot "ogc-cite-observation-wfs20-a$Number-r1") `
            'official output'
    }
}

function Assert-AbsoluteRunnerPaths([object]$Paths) {
    foreach ($property in $Paths.PSObject.Properties) {
        if (-not [IO.Path]::IsPathFullyQualified([string]$property.Value)) {
            throw "runner path is not absolute: $($property.Name)"
        }
    }
}

$paths = Get-RunnerPaths $AttemptNumber
Assert-AbsoluteRunnerPaths $paths

if ($SelfTest) {
    $relativeRejected = $false
    try {
        Assert-ConfinedPath $paths.Attempt '.\relative' 'self-test relative path' | Out-Null
    }
    catch {
        $relativeRejected = $true
    }
    if (-not $relativeRejected) { throw 'relative runner path was not rejected' }
    [pscustomobject]@{
        schema_version = 1
        absolute_path_count = @($paths.PSObject.Properties).Count
        attempt_local_confinement = 'PASS'
        relative_path_rejection = 'PASS'
        runner_executed = $false
    } | ConvertTo-Json
    exit 0
}

if (-not $Apply) { throw 'Use -SelfTest or explicitly authorize execution with -Apply' }
foreach ($input in @(
        [pscustomobject]@{ Path = $paths.Attempt; Type = 'Container' },
        [pscustomobject]@{ Path = $paths.Binary; Type = 'Leaf' },
        [pscustomobject]@{ Path = $paths.SourcePreparation; Type = 'Container' },
        [pscustomobject]@{ Path = $paths.Environment; Type = 'Leaf' },
        [pscustomobject]@{ Path = $paths.Data; Type = 'Container' },
        [pscustomobject]@{ Path = $paths.History; Type = 'Leaf' },
        [pscustomobject]@{ Path = $paths.Cache; Type = 'Container' },
        [pscustomobject]@{ Path = $paths.Evidence; Type = 'Container' }
    )) {
    if (-not (Test-Path -LiteralPath $input.Path -PathType $input.Type)) {
        throw 'absolute runner input is missing or has the wrong type'
    }
    $item = Get-Item -LiteralPath $input.Path -Force
    if ($item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'linked runner input is rejected'
    }
}
if (Test-Path -LiteralPath $paths.Output) { throw 'official output already exists' }
if (-not (Test-Path -LiteralPath (Split-Path -Parent $paths.State) -PathType Container)) {
    throw 'candidate state parent is missing'
}

$marker = Join-Path $paths.Evidence 'wfs20-official-invoked.marker'
$stdout = Join-Path $paths.Evidence 'wfs20-official-invocation.log'
$stderr = Join-Path $paths.Evidence 'wfs20-official-invocation.stderr.log'
foreach ($path in @($marker, $stdout, $stderr)) {
    if (Test-Path -LiteralPath $path) { throw 'official invocation evidence already exists' }
}
$bytes = [Text.UTF8Encoding]::new($false).GetBytes(
    [DateTime]::UtcNow.ToString('O') + "`n"
)
$stream = [IO.File]::Open(
    $marker, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None
)
try {
    $stream.Write($bytes, 0, $bytes.Length)
    $stream.Flush($true)
}
finally {
    $stream.Dispose()
    [Array]::Clear($bytes, 0, $bytes.Length)
}

$runner = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot 'run-ogc-cite-console.ps1'))
$pwsh = (Get-Command pwsh -ErrorAction Stop).Source
$arguments = @(
    '-NoProfile', '-File', $runner,
    '-SuiteId', 'ets-wfs20',
    '-Target', 'candidate',
    '-CandidateBinary', $paths.Binary,
    '-SourcePreparationDirectory', $paths.SourcePreparation,
    '-OutputDirectory', $paths.Output,
    '-EnvFile', $paths.Environment,
    '-CandidateAttemptDirectory', $paths.Attempt,
    '-CandidateDataDirectory', $paths.Data,
    '-AuthenticatedForwarding',
    '-CandidateHistoryPath', $paths.History,
    '-CandidateTileCacheDirectory', $paths.Cache,
    '-CandidateStatePath', $paths.State,
    '-CandidateLockSchema', "tastegeo_wfs_lock_a$AttemptNumber",
    '-CandidateLockPrefix', 'wfs',
    '-StartupTimeoutSeconds', '60'
)
if ($Wfs202ExecutionProfile) {
    $arguments += '-Wfs202ExecutionProfile'
}
$process = Start-Process -FilePath $pwsh -ArgumentList $arguments `
    -WorkingDirectory $repositoryRoot -RedirectStandardOutput $stdout `
    -RedirectStandardError $stderr -WindowStyle Hidden -PassThru -Wait
Write-Output "ATTEMPT${AttemptNumber}_OFFICIAL_PROCESS_EXIT=$($process.ExitCode)"
if (Test-Path -LiteralPath $stdout) { Get-Content -LiteralPath $stdout -Tail 20 }
if ((Get-Item -LiteralPath $stderr).Length -gt 0) {
    Write-Output "ATTEMPT${AttemptNumber}_RUNNER_STDERR_PRESENT=TRUE"
}
exit $process.ExitCode
