$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$root = Join-Path $repo 'resources/verification/windows-integrated-20261014'
$bin = Join-Path $root 'vendor/pgsql/bin'
$expectedData = Join-Path $root 'postgis'
$identity = & (Join-Path $bin 'psql.exe') -X -At -h 127.0.0.1 -p 5559 -U geo_qa -d geo_windows_qa -c "SELECT current_setting('data_directory')"
if ($LASTEXITCODE -or [IO.Path]::GetFullPath($identity.Trim()) -ine $expectedData) { throw 'Foreign database cluster' }
$rows = & (Join-Path $bin 'psql.exe') -X -At -h 127.0.0.1 -p 5559 -U geo_qa -d geo_windows_qa -c 'SELECT json_agg(t ORDER BY id) FROM (SELECT id,name,revision,ST_AsText(geom) AS geometry FROM qa_edit.features) t'
if ($LASTEXITCODE) { throw 'Final DB readback failed' }
[IO.File]::WriteAllText((Join-Path $root 'preserved-db-rows.json'), ($rows | Out-String).Trim())
& (Join-Path $bin 'pg_ctl.exe') -D $expectedData -w -m fast stop *> (Join-Path $root 'postgis-stop.log')
if ($LASTEXITCODE) { throw 'Owned DB stop failed' }
$owned = @(Get-CimInstance Win32_Process | Where-Object { $_.Name -in @('java.exe','cmd.exe') -and $_.CommandLine -and $_.CommandLine.Contains((Join-Path $root 'idp/keycloak-26.8.1')) })
foreach ($process in $owned) { Stop-Process -Id $process.ProcessId -Force -ErrorAction Stop }
$ports = @(3259,6859,5559,8559,8560)
$listeners = @(Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Where-Object LocalPort -in $ports)
if ($listeners.Count) { throw 'Owned test ports remain open' }
if (@(Get-Service -Name 'tastegeo-server-qa-20261014','tastegeo-admin-qa-20261014' -ErrorAction SilentlyContinue).Count) { throw 'Uninstall owned services first' }
@{pass=$true;portsClosed=$ports;idpOwnedProcessesStopped=@($owned | Select-Object Name,ProcessId);dbStopped=$true;fixturesPreserved=$true;operationalWrites=$false} | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $root 'shutdown.json') -Encoding UTF8
