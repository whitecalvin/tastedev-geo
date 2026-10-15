param([ValidateSet('server','admin')][string]$Name)
$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$root = Join-Path $repo 'resources/verification/rest-publication-20261015'
$record = (Get-Content (Join-Path $root 'processes.json') -Raw | ConvertFrom-Json).processes | Where-Object name -eq $Name
$port = if ($Name -eq 'server') { 6865 } else { 3265 }
$listeners = @(Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue)
if ($listeners.Count -ne 1 -or $listeners[0].OwningProcess -ne $record.pid) { throw 'Foreign or missing listener' }
$proc = Get-CimInstance Win32_Process -Filter "ProcessId=$($record.pid)"
if ([IO.Path]::GetFullPath($proc.ExecutablePath) -ine [IO.Path]::GetFullPath($record.file)) { throw 'Foreign executable' }
if ($Name -eq 'admin' -and -not $proc.CommandLine.Replace('/','\').Contains($record.args[0].Replace('/','\'))) { throw 'Foreign Admin entry' }
Stop-Process -Id $record.pid
@{name=$Name;pid=$record.pid;port=$port;ownershipChecked=$true;at=[DateTime]::UtcNow.ToString('o')} | ConvertTo-Json | Set-Content (Join-Path $root ("stopped-$Name-" + [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfff') + '.json')) -Encoding UTF8
Write-Output "Owned $Name stopped; fixture preserved"
