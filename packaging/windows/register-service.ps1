[CmdletBinding()]
param([string]$ServiceName = 'tastegeo-server', [switch]$Start)
$ErrorActionPreference = 'Stop'
$packageRoot = [IO.Path]::GetFullPath($PSScriptRoot)
$programData = Join-Path $env:ProgramData 'TasteGeo'
$configPath = Join-Path $programData 'native.json'
[IO.Directory]::CreateDirectory($programData) | Out-Null
foreach ($name in @('data','cache','state')) {
    [IO.Directory]::CreateDirectory((Join-Path $programData $name)) | Out-Null
}
if (-not (Test-Path -LiteralPath $configPath -PathType Leaf)) {
    $config = Get-Content -LiteralPath (Join-Path $packageRoot 'native-config.example.json') -Raw |
        ConvertFrom-Json -Depth 10
    $config.data_dir = Join-Path $programData 'data'
    $config.tile_cache_dir = Join-Path $programData 'cache'
    $config.state_path = Join-Path $programData 'state\runtime-state.json'
    $config | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $configPath -Encoding utf8NoBOM
}
& (Join-Path $packageRoot 'install-windows-native-service.ps1') `
    -ServiceName $ServiceName -BinaryPath (Join-Path $packageRoot 'tastegeo-server.exe') `
    -ConfigPath $configPath -NssmPath (Join-Path $packageRoot 'nssm.exe') -Apply
if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Windows service registration failed.' }
if ($Start) { Start-Service -Name $ServiceName }
