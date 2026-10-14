$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$root = Join-Path $repo 'resources/verification/edit-session-recovery-20261015'
$bin = Join-Path $repo 'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
$identity = & "$bin/psql.exe" -X -At -h 127.0.0.1 -p 5561 -U geo_draft -d geo_draft -c "SELECT current_setting('data_directory')"
if ($LASTEXITCODE -or [IO.Path]::GetFullPath($identity.Trim()) -ine (Join-Path $root 'postgis')) { throw 'Foreign DB cluster' }
$rows = & "$bin/psql.exe" -X -At -h 127.0.0.1 -p 5561 -U geo_draft -d geo_draft -c 'SELECT json_agg(t ORDER BY id) FROM (SELECT id,name,revision,ST_AsText(geom) AS geometry FROM qa_edit.features) t'
if ($LASTEXITCODE) { throw 'DB readback failed' }
[IO.File]::WriteAllText((Join-Path $root 'final-db-rows.json'), ($rows | Out-String).Trim())
$stopped = @()
foreach ($port in @(3261,6861,8561)) {
    $listener = @(Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue)
    if ($listener.Count -ne 1) { throw "Expected one owned listener on $port" }
    $proc = Get-CimInstance Win32_Process -Filter "ProcessId=$($listener[0].OwningProcess)"
    $command = $proc.CommandLine.Replace('/','\')
    $owned = if ($port -eq 3261) { $proc.Name -eq 'node.exe' -and $command.Contains((Join-Path $repo 'apps/admin/.runtime/edit-session-final-20261015/standalone/server.cjs').Replace('/','\')) }
        elseif ($port -eq 6861) { $proc.Name -eq 'tastegeo-server.exe' -and [IO.Path]::GetFullPath($proc.ExecutablePath) -ieq (Join-Path $repo 'resources/verification/windows-integrated-20261014/payload/tastegeo-server.exe') }
        else { $proc.Name -eq 'java.exe' -and $command.Contains((Join-Path $root 'idp')) }
    if (-not $owned) { throw "Foreign process on $port" }
    Stop-Process -Id $proc.ProcessId -ErrorAction Stop
    $stopped += @{port=$port;pid=$proc.ProcessId;name=$proc.Name;ownershipChecked=$true}
}
$pg = Start-Process -FilePath "$bin/pg_ctl.exe" -ArgumentList @('-D',('"' + (Join-Path $root 'postgis') + '"'),'-w','-m','fast','stop') -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $root 'pg-stop.log') -RedirectStandardError (Join-Path $root 'pg-stop.error.log')
if (-not $pg.WaitForExit(30000) -or $pg.ExitCode -ne 0) { throw 'Owned PostgreSQL stop failed' }
$ports = @(3261,6861,5561,8561,8562)
if (@(Get-NetTCPConnection -State Listen | Where-Object LocalPort -in $ports).Count) { throw 'Owned ports still open' }
@{pass=$true;portsClosed=$ports;stopped=$stopped;dbOwnershipChecked=$true;dbRowsSha256=(Get-FileHash (Join-Path $root 'final-db-rows.json')).Hash.ToLower();fixturesPreserved=$true;operationalWrites=$false;servicesInstalled=$false} | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $root 'shutdown.json') -Encoding UTF8
Write-Output 'Owned runtimes stopped; fixtures and evidence preserved'
