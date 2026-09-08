$ErrorActionPreference = 'Stop'

$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$toolchainFile = Join-Path $projectRoot 'rust-toolchain.toml'
$toolchainDocument = Get-Content -LiteralPath $toolchainFile -Raw -Encoding UTF8
$channelMatch = [regex]::Match($toolchainDocument, '(?m)^channel\s*=\s*"([^"]+)"\s*$')
if (-not $channelMatch.Success) {
    throw 'Pinned Rust toolchain channel is missing'
}
$channel = $channelMatch.Groups[1].Value
if ($channel -notmatch '^\d+\.\d+\.\d+$') {
    throw 'Pinned Rust toolchain channel must be an exact stable version'
}

$rustc = (& rustup which --toolchain $channel rustc).Trim()
$rustdoc = (& rustup which --toolchain $channel rustdoc).Trim()
$cargo = (& rustup which --toolchain $channel cargo).Trim()
$clippyDriver = (& rustup which --toolchain $channel clippy-driver).Trim()
foreach ($toolExecutable in @($rustc, $rustdoc, $cargo, $clippyDriver)) {
    if (-not (Test-Path -LiteralPath $toolExecutable -PathType Leaf)) {
        throw 'Pinned Rust toolchain component is unavailable'
    }
}

$toolchainBin = Split-Path -Parent $cargo
$pathEntries = @($env:PATH -split [IO.Path]::PathSeparator)
if ($toolchainBin -notin $pathEntries) {
    $env:PATH = "$toolchainBin$([IO.Path]::PathSeparator)$env:PATH"
}
$env:RUSTC = $rustc
$env:RUSTDOC = $rustdoc
$env:CARGO = $cargo

$actualVersion = (& $rustc --version).Trim()
if (-not $actualVersion.StartsWith("rustc $channel ", [StringComparison]::Ordinal)) {
    throw 'Active Rust compiler does not match the pinned channel'
}
