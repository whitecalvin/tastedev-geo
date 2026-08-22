param(
    [ValidateRange(1, 3600)]
    [int]$DurationSeconds = 30
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$nightlyCargo = (& rustup which --toolchain nightly cargo 2>$null | Out-String).Trim()
$nightlyRustc = (& rustup which --toolchain nightly rustc 2>$null | Out-String).Trim()
if (-not $nightlyCargo -or -not $nightlyRustc -or
    -not (Test-Path -LiteralPath $nightlyCargo -PathType Leaf) -or
    -not (Test-Path -LiteralPath $nightlyRustc -PathType Leaf)) {
    throw 'nightly Rust toolchain is unavailable'
}
$fuzzCommand = Get-Command cargo-fuzz -ErrorAction SilentlyContinue
if ($null -eq $fuzzCommand) { throw 'cargo-fuzz is unavailable' }
$fuzzLock = Join-Path $rust 'fuzz\Cargo.lock'
& $nightlyCargo metadata --manifest-path (Join-Path $rust 'fuzz\Cargo.toml') `
    --locked --no-deps --format-version 1 *> $null
if ($LASTEXITCODE -ne 0) { throw 'fuzz dependency lock is stale' }
$fuzzLockDigest = (Get-FileHash -LiteralPath $fuzzLock -Algorithm SHA256).Hash

$runtimeCandidates = @()
foreach ($root in @('C:\Program Files\LLVM', 'C:\Program Files\Microsoft Visual Studio')) {
    if (Test-Path -LiteralPath $root -PathType Container) {
        $runtimeCandidates += Get-ChildItem -LiteralPath $root -Recurse -File `
            -Filter 'clang_rt.asan_dynamic-x86_64.dll' -ErrorAction SilentlyContinue
    }
}
if ($runtimeCandidates.Count -eq 0) { throw 'Windows ASan runtime is unavailable' }

$temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar)
$temporaryRoot = Join-Path $temporaryBase ("geoserver-rs-local-fuzz-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
$separator = [IO.Path]::DirectorySeparatorChar
$pattern = '^' + [regex]::Escape($temporaryBase + $separator + "geoserver-rs-local-fuzz-$PID-") + '[0-9a-f]{32}$'
if ([IO.Path]::GetFullPath($temporaryRoot) -notmatch $pattern) { throw 'local fuzz root is invalid' }
[IO.Directory]::CreateDirectory($temporaryRoot) | Out-Null

$previousPath = $env:PATH
$previousRustc = $env:RUSTC
$previousOffline = $env:CARGO_NET_OFFLINE
try {
    $env:PATH = "$(Split-Path -Parent $nightlyCargo);$($runtimeCandidates[0].DirectoryName);$previousPath"
    $env:RUSTC = $nightlyRustc
    $env:CARGO_NET_OFFLINE = 'true'
    Push-Location $rust
    try {
        foreach ($target in @('geometry_parsers', 'geotiff_open', 'service_parsers')) {
            $corpus = Join-Path $temporaryRoot "$target-corpus"
            $artifacts = Join-Path $temporaryRoot "$target-artifacts"
            [IO.Directory]::CreateDirectory($corpus) | Out-Null
            [IO.Directory]::CreateDirectory($artifacts) | Out-Null
            $artifactPrefix = [IO.Path]::GetFullPath($artifacts).TrimEnd($separator) + $separator
            & $fuzzCommand.Source run $target $corpus -- `
                "-max_total_time=$DurationSeconds" '-print_final_stats=1' `
                "-artifact_prefix=$artifactPrefix" *> $null
            if ($LASTEXITCODE -ne 0) { throw 'local fuzz target failed' }
            Write-Output "LOCAL_FUZZ_TARGET=$target PASS"
        }
    } finally {
        Pop-Location
    }
} finally {
    $env:PATH = $previousPath
    $env:RUSTC = $previousRustc
    $env:CARGO_NET_OFFLINE = $previousOffline
    $resolvedRoot = [IO.Path]::GetFullPath($temporaryRoot)
    if ($resolvedRoot -match $pattern -and [IO.Directory]::Exists($resolvedRoot)) {
        [IO.Directory]::Delete($resolvedRoot, $true)
    }
}

if ((Get-FileHash -LiteralPath $fuzzLock -Algorithm SHA256).Hash -cne $fuzzLockDigest) {
    throw 'local fuzz changed the dependency lock'
}

Write-Output 'LOCAL_FUZZ_TARGET_COUNT=3'
Write-Output 'LOCAL_FUZZ_GATE=PASS'
