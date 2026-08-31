$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Test-OgcCiteRuntimeLayout([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) { return $false }
    foreach ($relative in @(
            'data_dir',
            'cache',
            'history/feature-history.json',
            'state'
        )) {
        if (-not (Test-Path -LiteralPath (Join-Path $Path $relative))) {
            return $false
        }
    }
    $true
}

function Resolve-OgcCiteAttemptRuntimeDirectory([string]$Path) {
    $resolved = [IO.Path]::GetFullPath($Path)
    $input = Get-Item -LiteralPath $resolved -Force
    if (-not $input.PSIsContainer -or $input.LinkType -or
        ($input.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'preflight runtime input is linked or invalid'
    }

    $directLayout = Test-OgcCiteRuntimeLayout $input.FullName
    $attemptState = Join-Path $input.FullName 'runtime-preparation-state.json'
    $attemptRuntime = Join-Path $input.FullName 'official-wfs20'
    $attemptLayout = (Test-Path -LiteralPath $attemptState -PathType Leaf) -and
        (Test-OgcCiteRuntimeLayout $attemptRuntime)

    if ($directLayout -and $attemptLayout) {
        throw 'preflight runtime input is ambiguous'
    }
    if ($attemptLayout) {
        $runtime = Get-Item -LiteralPath $attemptRuntime -Force
        if ($runtime.LinkType -or
            ($runtime.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
            throw 'preflight attempt runtime is linked or invalid'
        }
        return $runtime
    }
    if ($directLayout) { return $input }
    throw 'preflight runtime directory is incomplete'
}
