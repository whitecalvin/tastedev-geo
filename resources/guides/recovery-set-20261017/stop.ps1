$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$root = Join-Path $repo 'resources/verification/recovery-set-20261017'
foreach ($name in @('admin','server','proxy')) { & (Join-Path $PSScriptRoot 'stop-app.ps1') -Name $name }
$data = Join-Path $root 'postgis'
$lines = Get-Content (Join-Path $data 'postmaster.pid')
if ([IO.Path]::GetFullPath($lines[1]) -ine [IO.Path]::GetFullPath($data) -or $lines[3] -ne '5590') { throw 'Foreign PostGIS state' }
$listener = @(Get-NetTCPConnection -LocalPort 5590 -State Listen)
if ($listener.Count -ne 1 -or $listener[0].OwningProcess -ne [int]$lines[0]) { throw 'Foreign PostGIS listener' }
$proc = Get-CimInstance Win32_Process -Filter "ProcessId=$($lines[0])"
$pg = Join-Path $repo 'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
if ([IO.Path]::GetFullPath($proc.ExecutablePath) -ine [IO.Path]::GetFullPath((Join-Path $pg 'postgres.exe'))) { throw 'Foreign PostGIS executable' }
& (Join-Path $pg 'pg_ctl.exe') -D $data -m fast -w stop
if ($LASTEXITCODE -ne 0) { throw 'Owned PostGIS stop failed' }
if (@(Get-NetTCPConnection -State Listen | Where-Object LocalPort -in @(3308,6910,6911,5590)).Count) { throw 'Owned ports still open' }
@{pass=$true;portsClosed=@(3308,6910,6911,5590);postgisOwnershipChecked=$true;fixturesPreserved=$true;operationalDataUsed=$false;servicesInstalled=$false;at=[DateTime]::UtcNow.ToString('o')} | ConvertTo-Json | Set-Content (Join-Path $root 'shutdown-state.json') -Encoding UTF8
Write-Output 'Owned Server/Admin/PostGIS stopped; fixtures preserved'
