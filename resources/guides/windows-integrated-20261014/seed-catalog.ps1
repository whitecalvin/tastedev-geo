$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$root = Join-Path $repo 'resources/verification/windows-integrated-20261014'
$envFile = Join-Path $root 'service-data/config/server.env'
$tokenLine = [IO.File]::ReadAllLines($envFile) | Where-Object { $_ -match '^GEOSERVER_RS_ADMIN_BEARER_TOKEN=' } | Select-Object -First 1
$headers = @{Authorization='Bearer ' + $tokenLine.Split('=',2)[1]}
$results = @()
try {
    foreach ($entry in @(
        @{path='/rest/workspaces.json';body=@{workspace=@{name='qa'}}},
        @{path='/rest/workspaces/qa/datastores.json';body=@{dataStore=@{name='postgis';type='PostGIS';connectionParameters=@{secretReference=@{string='POSTGIS_URL'};schema=@{string='qa_edit'}}}}},
        @{path='/rest/workspaces/qa/datastores/postgis/featuretypes.json';body=@{featureType=@{name='features';nativeName='features';srs='EPSG:4326'}}}
    )) {
        $response = Invoke-WebRequest ('http://127.0.0.1:6859' + $entry.path) -Method Post -Headers $headers -ContentType 'application/json' -Body ($entry.body | ConvertTo-Json -Depth 8 -Compress) -UseBasicParsing
        $results += @{path=$entry.path;status=$response.StatusCode}
    }
    @{pass=$true;results=$results} | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $root 'catalog-seed.json') -Encoding UTF8
} catch {
    @{pass=$false;results=$results;error=$_.Exception.Message} | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $root 'catalog-seed.json') -Encoding UTF8
    exit 1
}
