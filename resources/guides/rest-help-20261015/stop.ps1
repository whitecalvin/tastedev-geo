$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$root = Join-Path $repo 'resources/verification/rest-help-20261015'
$records = (Get-Content (Join-Path $root 'processes.json') -Raw | ConvertFrom-Json).processes
$stopped = @()
foreach ($item in @(@{port=3263;name='admin'},@{port=6863;name='server'})) {
    $record = $records | Where-Object name -eq $item.name
    $listener = @(Get-NetTCPConnection -LocalPort $item.port -State Listen -ErrorAction SilentlyContinue)
    if ($listener.Count -ne 1 -or $listener[0].OwningProcess -ne $record.pid) { throw 'Foreign/missing fixture listener' }
    $proc = Get-CimInstance Win32_Process -Filter "ProcessId=$($record.pid)"
    if ([IO.Path]::GetFullPath($proc.ExecutablePath) -ine [IO.Path]::GetFullPath($record.file)) { throw 'Foreign fixture executable' }
    if ($item.name -eq 'admin' -and -not $proc.CommandLine.Replace('/','\').Contains($record.args[0].Replace('/','\'))) { throw 'Foreign Admin entry' }
    Stop-Process -Id $record.pid -ErrorAction Stop
    $stopped += @{name=$item.name;pid=$record.pid;port=$item.port;ownershipChecked=$true}
}
if (@(Get-NetTCPConnection -State Listen | Where-Object LocalPort -in @(3263,6863)).Count) { throw 'Fixture ports still open' }
@{pass=$true;portsClosed=@(3263,6863);stopped=$stopped;fixturesPreserved=$true;operationalDataUsed=$false;servicesInstalled=$false} | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $root ('shutdown-' + [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfff') + '.json')) -Encoding UTF8
Write-Output 'Owned REST test processes stopped; fixture preserved'
