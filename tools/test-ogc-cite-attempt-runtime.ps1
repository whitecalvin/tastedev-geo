$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

. (Join-Path $PSScriptRoot 'ogc-cite-attempt-runtime.ps1')

function Initialize-TestRuntime([string]$Path) {
    foreach ($relative in @('data_dir', 'cache', 'history', 'state')) {
        [IO.Directory]::CreateDirectory((Join-Path $Path $relative)) | Out-Null
    }
    [IO.File]::WriteAllText(
        (Join-Path $Path 'history/feature-history.json'),
        "{`n  `"schema_version`": 1,`n  `"chains`": []`n}`n",
        [Text.UTF8Encoding]::new($false)
    )
}

$testRoot = Join-Path ([IO.Path]::GetTempPath()) (
    'tastegeo-attempt-runtime-' + [Guid]::NewGuid().ToString('N')
)
[IO.Directory]::CreateDirectory($testRoot) | Out-Null
try {
    $attempt = Join-Path $testRoot 'attempt'
    $runtime = Join-Path $attempt 'official-wfs20'
    Initialize-TestRuntime $runtime
    [IO.File]::WriteAllText(
        (Join-Path $attempt 'runtime-preparation-state.json'),
        "{`"schema_version`":1}`n",
        [Text.UTF8Encoding]::new($false)
    )

    $fromAttempt = Resolve-OgcCiteAttemptRuntimeDirectory $attempt
    $fromRuntime = Resolve-OgcCiteAttemptRuntimeDirectory $runtime
    if ($fromAttempt.FullName -cne $fromRuntime.FullName -or
        $fromRuntime.FullName -cne [IO.Path]::GetFullPath($runtime)) {
        throw 'attempt and direct runtime inputs did not normalize identically'
    }

    $incomplete = Join-Path $testRoot 'incomplete'
    [IO.Directory]::CreateDirectory($incomplete) | Out-Null
    $incompleteRejected = $false
    try { Resolve-OgcCiteAttemptRuntimeDirectory $incomplete | Out-Null }
    catch { $incompleteRejected = $true }
    if (-not $incompleteRejected) { throw 'incomplete runtime input was accepted' }

    $ambiguous = Join-Path $testRoot 'ambiguous'
    Initialize-TestRuntime $ambiguous
    Initialize-TestRuntime (Join-Path $ambiguous 'official-wfs20')
    [IO.File]::WriteAllText(
        (Join-Path $ambiguous 'runtime-preparation-state.json'),
        "{`"schema_version`":1}`n",
        [Text.UTF8Encoding]::new($false)
    )
    $ambiguousRejected = $false
    try { Resolve-OgcCiteAttemptRuntimeDirectory $ambiguous | Out-Null }
    catch { $ambiguousRejected = $true }
    if (-not $ambiguousRejected) { throw 'ambiguous runtime input was accepted' }

    Write-Output 'OGC_CITE_ATTEMPT_RUNTIME_NORMALIZATION=PASS'
    Write-Output 'OGC_CITE_DIRECT_RUNTIME_NORMALIZATION=PASS'
    Write-Output 'OGC_CITE_INCOMPLETE_RUNTIME_REJECTION=PASS'
    Write-Output 'OGC_CITE_AMBIGUOUS_RUNTIME_REJECTION=PASS'
} finally {
    $resolved = [IO.Path]::GetFullPath($testRoot)
    $tempPrefix = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
    if ($resolved.StartsWith($tempPrefix, [StringComparison]::OrdinalIgnoreCase) -and
        (Split-Path -Leaf $resolved).StartsWith(
            'tastegeo-attempt-runtime-', [StringComparison]::Ordinal
        )) {
        Remove-Item -LiteralPath $resolved -Recurse -Force -ErrorAction SilentlyContinue
    }
}
