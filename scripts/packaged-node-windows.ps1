# Fixed package input; never changes the system Node installation or PATH.
function Resolve-GeoPackagedNode {
    param([Parameter(Mandatory)][string]$CacheRoot)
    $ErrorActionPreference = 'Stop'
    $name = 'node-v24.22.3-win-x64'
    $archiveHash = 'e612af99f626ab415ea225af6bce5c971feb448cb5cae250bb1c3fa50c5f7d9f'
    [IO.Directory]::CreateDirectory($CacheRoot) | Out-Null
    $archive = Join-Path $CacheRoot "$name.zip"
    if (-not (Test-Path -LiteralPath $archive)) {
        $partial = Join-Path $CacheRoot "$name.$([guid]::NewGuid().ToString('N')).partial"
        Invoke-WebRequest "https://nodejs.org/dist/v24.22.3/$name.zip" -OutFile $partial
        if ((Get-FileHash $partial -Algorithm SHA256).Hash.ToLowerInvariant() -cne $archiveHash) { throw 'GEO Node archive checksum mismatch; partial preserved.' }
        Move-Item -LiteralPath $partial -Destination $archive -ErrorAction Stop
    }
    if ((Get-FileHash $archive -Algorithm SHA256).Hash.ToLowerInvariant() -cne $archiveHash) { throw 'GEO cached Node archive checksum mismatch.' }
    $runtimeHome = Join-Path $CacheRoot $name
    if (-not (Test-Path -LiteralPath $runtimeHome)) {
        $extract = Join-Path $CacheRoot ('extract-' + [guid]::NewGuid().ToString('N'))
        Expand-Archive -LiteralPath $archive -DestinationPath $extract
        Move-Item -LiteralPath (Join-Path $extract $name) -Destination $runtimeHome -ErrorAction Stop
        [IO.Directory]::Delete($extract)
    }
    $executable = Join-Path $runtimeHome 'node.exe'
    if ((Get-FileHash $executable -Algorithm SHA256).Hash.ToLowerInvariant() -cne '86fc4785327db5f5c7558dc6156c543b433c313e813a222e088086222ab4afa6') { throw 'GEO Node executable checksum mismatch.' }
    if ((& $executable --version).Trim() -cne 'v24.22.3') { throw 'GEO package requires exactly Node.js 24.22.3.' }
    if (-not (Test-Path -LiteralPath (Join-Path $runtimeHome 'LICENSE') -PathType Leaf)) { throw 'GEO Node LICENSE missing.' }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        $stream = $zip.GetEntry("$name/LICENSE").Open()
        $sha = [Security.Cryptography.SHA256]::Create()
        try { $expectedLicense = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '') }
        finally { $stream.Dispose(); $sha.Dispose() }
        if ((Get-FileHash (Join-Path $runtimeHome 'LICENSE') -Algorithm SHA256).Hash -cne $expectedLicense) { throw 'GEO cached Node LICENSE changed.' }
    } finally { $zip.Dispose() }
    return $runtimeHome
}
