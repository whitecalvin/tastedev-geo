param([string]$Root)
$ErrorActionPreference = 'Stop'
$owned = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../verification/rest-publication-recovery-20261015'))
if ([IO.Path]::GetFullPath($Root) -ine $owned) { throw 'Foreign fixture root' }
$path = Join-Path $owned 'state/native.json.lock'
$file = [IO.File]::Open($path,[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::ReadWrite)
try {
    $file.Lock(0,[long]::MaxValue)
    [IO.File]::SetLastWriteTimeUtc($path,[DateTime]::new(2000,1,1))
    [IO.File]::WriteAllText((Join-Path $owned 'kernel-ready.json'),("{`"pid`":$PID}"))
    while ($true) { Start-Sleep -Seconds 1 }
} finally { $file.Dispose() }
