[CmdletBinding()]
param([string]$ServiceName = 'tastegeo-server')
$ErrorActionPreference = 'Stop'
$packageRoot = [IO.Path]::GetFullPath($PSScriptRoot)
& (Join-Path $packageRoot 'remove-windows-native-service.ps1') `
    -ServiceName $ServiceName -ExpectedBinaryPath (Join-Path $packageRoot 'tastegeo-server.exe') `
    -NssmPath (Join-Path $packageRoot 'nssm.exe') -Apply
if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Windows service removal failed.' }
Write-Output 'TasteGeo service removed. ProgramData configuration and runtime data were preserved.'
