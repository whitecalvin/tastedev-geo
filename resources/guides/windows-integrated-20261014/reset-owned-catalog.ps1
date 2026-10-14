$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$root = Join-Path $repo 'resources/verification/windows-integrated-20261014'
$data = Join-Path $root 'service-data'
foreach ($name in @('tastegeo-admin-qa-20261014','tastegeo-server-qa-20261014')) {
    $record = Get-CimInstance Win32_Service -Filter "Name='$name'"
    if (-not $record.PathName.Contains('"' + (Join-Path $root 'payload/tastegeo-service.exe') + '"')) { throw 'Foreign service' }
    if ((Get-Service $name -ErrorAction Stop).Status -ne 'Stopped') {
        Stop-Service $name
        (Get-Service $name).WaitForStatus('Stopped', [TimeSpan]::FromSeconds(30))
    }
}
$config = Get-Content (Join-Path $data 'config/native.json') -Raw | ConvertFrom-Json
if ([IO.Path]::GetFullPath($config.data_dir) -ine (Join-Path $data 'data') -or
    [IO.Path]::GetFullPath($config.state_path) -ine (Join-Path $data 'state/runtime-state.json')) { throw 'Foreign native configuration' }
foreach ($name in @('runtime-state.json','runtime-state.json.bak')) {
    $source = [IO.Path]::GetFullPath((Join-Path $data ('state/' + $name)))
    $destination = $source + '.pre-isolation-' + [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfff')
    if (-not $source.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase) -or
        -not $destination.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Path escaped fixture' }
    if (Test-Path $source) {
        if (Test-Path $destination) { throw 'Preserved diagnostic state already exists' }
        Move-Item -LiteralPath $source -Destination $destination
    }
}
$workspace = Join-Path $data 'data/workspaces/qa'
$typeRoot = Join-Path $workspace 'postgis/features'
New-Item -ItemType Directory -Path $typeRoot -Force | Out-Null
$files = @{
    'workspace.xml'='<workspace><name>qa</name></workspace>'
    'namespace.xml'='<namespace><prefix>qa</prefix><uri>urn:qa:windows-integrated</uri></namespace>'
    'postgis/datastore.xml'='<dataStore><name>postgis</name><type>PostGIS</type><connectionParameters><entry key="secretReference">POSTGIS_URL</entry><entry key="schema">qa_edit</entry></connectionParameters></dataStore>'
    'postgis/features/featuretype.xml'='<featureType><name>features</name><nativeName>features</nativeName><srs>EPSG:4326</srs></featureType>'
    'postgis/features/layer.xml'='<layer><name>features</name><type>VECTOR</type><resource class="featureType"><name>features</name></resource><enabled>true</enabled></layer>'
}
foreach ($entry in $files.GetEnumerator()) {
    $path = Join-Path $workspace $entry.Key
    if (Test-Path $path) {
        if ([IO.File]::ReadAllText($path) -cne $entry.Value) { throw 'Existing fixture content mismatch' }
    } else {
        [IO.File]::WriteAllText($path, $entry.Value, (New-Object Text.UTF8Encoding($false)))
    }
}
$hostFile = Join-Path $root 'payload/tastegeo-service.exe'
$before = (Get-FileHash $hostFile).Hash
Copy-Item -LiteralPath (Join-Path $repo 'target/release/tastegeo-service.exe') -Destination $hostFile -Force
@{pass=$true;preservedPriorState=$true;originalHostSha256=$before;fixedHostSha256=(Get-FileHash $hostFile).Hash;nativeRebuilt=$false;operationalWrites=$false} | ConvertTo-Json | Set-Content (Join-Path $root 'isolation-remediation.json') -Encoding UTF8
