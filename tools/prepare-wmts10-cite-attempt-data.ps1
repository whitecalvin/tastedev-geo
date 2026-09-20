[CmdletBinding()]
param(
    [ValidateRange(1, 99)] [int]$AttemptNumber,
    [Parameter(Mandatory)] [string]$SourceDirectory,
    [string]$SfProfileDirectory,
    [switch]$Apply
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$attempt = [IO.Path]::GetFullPath((Join-Path $repositoryRoot (
            ".runtime/wfs20-cite-attempt-$AttemptNumber"
        )))
$dataDirectory = Join-Path $attempt 'official-combined/data_dir'
$evidenceDirectory = Join-Path $attempt 'candidate/evidence'
$passMarker = Join-Path $evidenceDirectory 'wmts10-data-admission.pass.marker'
$stdout = Join-Path $evidenceDirectory 'wmts10-data-admission.stdout.log'
$stderr = Join-Path $evidenceDirectory 'wmts10-data-admission.stderr.log'

if (-not $Apply) { throw 'Explicitly authorize WMTS data admission with -Apply' }
foreach ($path in @($passMarker, $stdout, $stderr)) {
    if (Test-Path -LiteralPath $path) {
        throw 'WMTS data admission evidence already exists'
    }
}

& pwsh -NoProfile -File (Join-Path $PSScriptRoot 'initialize-wfs20-cite-data-dir.ps1') `
    -SourceDirectory ([IO.Path]::GetFullPath($SourceDirectory)) `
    -DestinationDirectory $dataDirectory -AttemptNumber $AttemptNumber -Wmts10Profile -Apply `
    1> $stdout 2> $stderr
if ($LASTEXITCODE -ne 0) { throw 'WMTS attempt data preparation failed' }

if ($SfProfileDirectory) {
    & pwsh -NoProfile -File (Join-Path $PSScriptRoot 'materialize-ogc-cite-sf-profile.ps1') `
        -DataDirectory $dataDirectory `
        -ProfileDirectory ([IO.Path]::GetFullPath($SfProfileDirectory)) `
        -EvidencePath (Join-Path $evidenceDirectory 'ogc-cite-sf-profile.json') -Apply `
        1>> $stdout 2>> $stderr
    if ($LASTEXITCODE -ne 0) { throw 'OGC CITE sf profile materialization failed' }
}

$previousDataDir = [Environment]::GetEnvironmentVariable('GEOSERVER_DATA_DIR', 'Process')
try {
    [Environment]::SetEnvironmentVariable('GEOSERVER_DATA_DIR', $null, 'Process')
    Push-Location -LiteralPath $repositoryRoot
    try {
        & cargo run --locked --offline --quiet -p tastegeo-catalog --bin wmts-cite-admission -- `
            $dataDirectory 1>> $stdout 2>> $stderr
        if ($LASTEXITCODE -ne 0) { throw 'WMTS catalog import admission failed' }
    } finally {
        Pop-Location
    }
} finally {
    [Environment]::SetEnvironmentVariable('GEOSERVER_DATA_DIR', $previousDataDir, 'Process')
}

$required = @(
    'WMTS10_CITE_DATA_MATERIALIZATION=PASS',
    'WMTS10_CITE_CATALOG_IMPORT=PASS',
    'WMTS10_CITE_PUBLISHED_LAYER=PASS',
    'WMTS10_CITE_DIMENSION_COUNT=2'
)
if ($SfProfileDirectory) {
    $required += @(
        'OGC_CITE_SF_PROFILE_MATERIALIZATION=PASS',
        'OGC_CITE_SF_PROFILE_FILE_COUNT=9'
    )
}
$output = Get-Content -LiteralPath $stdout -Raw -Encoding UTF8
foreach ($marker in $required) {
    if (-not $output.Contains($marker, [StringComparison]::Ordinal)) {
        throw 'WMTS data admission output is incomplete'
    }
}
[IO.File]::WriteAllText(
    $passMarker,
    [DateTime]::UtcNow.ToString('O') + "`n",
    [Text.UTF8Encoding]::new($false)
)
Write-Output 'WMTS10_CITE_DATA_ADMISSION=PASS'
