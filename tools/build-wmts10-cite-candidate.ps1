[CmdletBinding()]
param(
    [ValidateRange(1, 99)] [int]$AttemptNumber,
    [switch]$Apply
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$attempt = [IO.Path]::GetFullPath((Join-Path $repositoryRoot (
            ".runtime/wfs20-cite-attempt-$AttemptNumber"
        )))
$source = Join-Path $attempt 'candidate/source'
$target = Join-Path $attempt 'candidate/build-target'
$binary = Join-Path $attempt 'candidate/bin/tastegeo-server.exe'
$evidence = Join-Path $attempt 'candidate/evidence'
$admission = Join-Path $evidence 'wmts10-data-admission.pass.marker'
$sourceBinding = Join-Path $evidence 'source-binding.prebuild.json'
$buildMarker = Join-Path $evidence 'optimized-build-invoked.marker'
$stdout = Join-Path $evidence 'cargo-build.stdout.log'
$stderr = Join-Path $evidence 'cargo-build.stderr.log'

if (-not $Apply) { throw 'Explicitly authorize the optimized candidate build with -Apply' }
foreach ($required in @(
        [pscustomobject]@{ Path = $source; Type = 'Container' },
        [pscustomobject]@{ Path = $admission; Type = 'Leaf' },
        [pscustomobject]@{ Path = $sourceBinding; Type = 'Leaf' }
    )) {
    if (-not (Test-Path -LiteralPath $required.Path -PathType $required.Type)) {
        throw 'optimized build admission input is missing'
    }
}
foreach ($forbidden in @($binary, $buildMarker, $stdout, $stderr)) {
    if (Test-Path -LiteralPath $forbidden) {
        throw 'optimized build is not zero-state'
    }
}
[IO.File]::WriteAllText(
    $buildMarker,
    [DateTime]::UtcNow.ToString('O') + "`n",
    [Text.UTF8Encoding]::new($false)
)
$previousJobs = [Environment]::GetEnvironmentVariable('CARGO_BUILD_JOBS', 'Process')
$previousTarget = [Environment]::GetEnvironmentVariable('CARGO_TARGET_DIR', 'Process')
try {
    [Environment]::SetEnvironmentVariable('CARGO_BUILD_JOBS', '1', 'Process')
    [Environment]::SetEnvironmentVariable('CARGO_TARGET_DIR', $target, 'Process')
    Push-Location -LiteralPath $source
    try {
        & cargo build --locked --offline --release -p tastegeo-server --bin tastegeo-server `
            1> $stdout 2> $stderr
        $exitCode = $LASTEXITCODE
    } finally {
        Pop-Location
    }
} finally {
    [Environment]::SetEnvironmentVariable('CARGO_BUILD_JOBS', $previousJobs, 'Process')
    [Environment]::SetEnvironmentVariable('CARGO_TARGET_DIR', $previousTarget, 'Process')
}
if ($exitCode -ne 0) { throw 'optimized candidate build failed' }
$built = Join-Path $target 'release/server.exe'
if (-not (Test-Path -LiteralPath $built -PathType Leaf)) {
    throw 'optimized candidate binary is missing'
}
Copy-Item -LiteralPath $built -Destination $binary
Write-Output 'WMTS10_CITE_OPTIMIZED_BUILD=PASS'
Write-Output 'WMTS10_CITE_OPTIMIZED_BUILD_INVOCATIONS=1'
