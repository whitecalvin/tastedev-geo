[CmdletBinding()]
param(
    [ValidateRange(1, 99)]
    [int]$AttemptNumber,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$runtimeRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRoot '.runtime'))
$requiredRuntimeDirectories = @('data_dir', 'cache', 'history', 'logs', 'results', 'state')

function Write-NewUtf8([string]$Path, [string]$Text) {
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes($Text)
    try {
        $stream = [IO.File]::Open(
            $Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None
        )
        try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) }
        finally { $stream.Dispose() }
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Assert-ConfinedAttemptPath([string]$Path) {
    $resolved = [IO.Path]::GetFullPath($Path)
    $prefix = $runtimeRoot.TrimEnd([IO.Path]::DirectorySeparatorChar) +
        [IO.Path]::DirectorySeparatorChar
    if (-not $resolved.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'attempt runtime path escaped the repository runtime root'
    }
    $resolved
}

function Initialize-AttemptRuntime([string]$AttemptPath, [int]$Number) {
    $attempt = Assert-ConfinedAttemptPath $AttemptPath
    if (Test-Path -LiteralPath $attempt) {
        throw 'attempt runtime must not already exist'
    }

    $directories = @(
        $attempt,
        (Join-Path $attempt 'candidate'),
        (Join-Path $attempt 'candidate/source'),
        (Join-Path $attempt 'candidate/build-target'),
        (Join-Path $attempt 'candidate/bin'),
        (Join-Path $attempt 'candidate/evidence'),
        (Join-Path $attempt 'fixture'),
        (Join-Path $attempt 'official-combined'),
        (Join-Path $attempt 'official-wfs20')
    )
    $runtime = Join-Path $attempt 'official-wfs20'
    $combinedRuntime = Join-Path $attempt 'official-combined'
    $directories += @($requiredRuntimeDirectories | ForEach-Object { Join-Path $runtime $_ })
    $directories += @($requiredRuntimeDirectories | ForEach-Object {
            Join-Path $combinedRuntime $_
        })

    foreach ($directory in $directories) {
        [IO.Directory]::CreateDirectory($directory) | Out-Null
    }

    $history = Join-Path $runtime 'history/feature-history.json'
    Write-NewUtf8 $history "{`n  `"schema_version`": 1,`n  `"chains`": []`n}`n"
    Write-NewUtf8 (Join-Path $combinedRuntime 'history/feature-history.json') `
        "{`n  `"schema_version`": 1,`n  `"chains`": []`n}`n"

    $state = [ordered]@{
        schema_version = 1
        attempt = $Number
        runtime_directories = $requiredRuntimeDirectories
        history_relative_path = 'official-wfs20/history/feature-history.json'
        history_zero_state = $true
        fixture_started = $false
    }
    Write-NewUtf8 (Join-Path $attempt 'runtime-preparation-state.json') `
        (($state | ConvertTo-Json -Depth 4) + "`n")

    [pscustomobject]@{
        Attempt = $attempt
        DirectoryCount = $directories.Count
        History = $history
        State = Join-Path $attempt 'runtime-preparation-state.json'
    }
}

function Invoke-SelfTest {
    [IO.Directory]::CreateDirectory($runtimeRoot) | Out-Null
    $testRoot = Join-Path $runtimeRoot (
        '.wfs20-runtime-selftest-' + [Guid]::NewGuid().ToString('N')
    )
    try {
        $result = Initialize-AttemptRuntime $testRoot 99
        $missing = @($requiredRuntimeDirectories | Where-Object {
                -not (Test-Path -LiteralPath (
                        Join-Path $result.Attempt "official-wfs20/$_"
                    ) -PathType Container)
            })
        if ($missing.Count -ne 0) { throw 'required runtime directory was not created' }
        if (-not (Test-Path -LiteralPath $result.History -PathType Leaf)) {
            throw 'zero-state feature history was not created'
        }
        $history = Get-Content -LiteralPath $result.History -Raw -Encoding UTF8 | ConvertFrom-Json
        if ([int]$history.schema_version -ne 1 -or @($history.chains).Count -ne 0) {
            throw 'feature history is not zero-state'
        }
        if (Test-Path -LiteralPath (
                Join-Path $result.Attempt 'official-wfs20/feature-history.json'
            )) {
            throw 'legacy root-level feature history was created'
        }
        if (-not (Test-Path -LiteralPath (
                Join-Path $result.Attempt 'official-combined/data_dir'
            ) -PathType Container)) {
            throw 'suite-scoped combined data directory was not created'
        }
        $repeatRejected = $false
        try { Initialize-AttemptRuntime $testRoot 99 | Out-Null }
        catch { $repeatRejected = $true }
        if (-not $repeatRejected) { throw 'repeat runtime initialization was accepted' }

        [pscustomobject]@{
            schema_version = 1
            required_runtime_directory_count = $requiredRuntimeDirectories.Count
            history_location = 'PASS'
            history_zero_state = 'PASS'
            suite_scoped_data_directories = 'PASS'
            repeat_initialization_rejected = $true
            fixture_started = $false
        } | ConvertTo-Json
    } finally {
        $resolved = Assert-ConfinedAttemptPath $testRoot
        if (Test-Path -LiteralPath $resolved) {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }
if (-not $Apply) {
    throw 'Use -SelfTest or explicitly authorize attempt runtime initialization with -Apply'
}
$attempt = Join-Path $runtimeRoot "wfs20-cite-attempt-$AttemptNumber"
$result = Initialize-AttemptRuntime $attempt $AttemptNumber
Write-Output 'WFS20_ATTEMPT_RUNTIME_INITIALIZATION=PASS'
Write-Output "WFS20_ATTEMPT_RUNTIME_DIRECTORY_COUNT=$($result.DirectoryCount)"
Write-Output 'WFS20_ATTEMPT_HISTORY_ZERO_STATE=PASS'
