param(
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$definitionRoot = Join-Path $PSScriptRoot 'wfs10-cite-isolated'
$dockerfile = Join-Path $definitionRoot 'Dockerfile'
$override = Join-Path $definitionRoot 'compose.build.override.yml'

function Assert-BoundedRegularFile([string]$Path, [int64]$MaximumBytes) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or
        $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw 'isolated image definition is not a bounded regular file'
    }
}

function Assert-Definition([string]$DockerfilePath, [string]$OverridePath) {
    Assert-BoundedRegularFile $DockerfilePath 64KB
    Assert-BoundedRegularFile $OverridePath 16KB
    $docker = Get-Content -LiteralPath $DockerfilePath -Raw -Encoding UTF8
    $compose = Get-Content -LiteralPath $OverridePath -Raw -Encoding UTF8
    $fromCount = @($docker -split '\r?\n' | Where-Object { $_ -match '^FROM\s+' }).Count
    if ($fromCount -ne 1 -or
        $docker -notmatch '(?m)^FROM tomcat:11\.0-jdk\$\{JAVA_VERSION\}-temurin-jammy$' -or
        $docker -notmatch 'apt-get install -y --no-install-recommends curl unzip' -or
        $docker -notmatch '(?m)^USER tomcat$' -or
        $docker -notmatch '(?m)^ADD \$\{GEOSERVER_DATA_DIR_SRC\} \$\{GEOSERVER_DATA_DIR\}$') {
        throw 'isolated Dockerfile contract is invalid'
    }
    if ($compose -notmatch '(?m)^\s*dockerfile:\s*\$\{TASTEGEO_WFS10_ISOLATED_DOCKERFILE:\?[^}]+\}\s*$' -or
        $compose -match '(?m)^\s*(?:image|context|ports|volumes):') {
        throw 'isolated Compose override exceeds the Dockerfile-only build scope'
    }
    $dockerItem = Get-Item -LiteralPath $DockerfilePath -Force
    if (-not $dockerItem.FullName.StartsWith($root + [IO.Path]::DirectorySeparatorChar,
            [StringComparison]::OrdinalIgnoreCase)) {
        throw 'isolated Dockerfile is outside the Rust repository'
    }
}

Assert-Definition $dockerfile $override
Write-Output 'WFS10_CITE_ISOLATED_IMAGE_DOCKERFILE_COUNT=1'
Write-Output 'WFS10_CITE_ISOLATED_IMAGE_UNZIP_DEPENDENCY=True'
Write-Output 'WFS10_CITE_ISOLATED_IMAGE_SHARED_SOURCE_MUTATION=False'
Write-Output 'WFS10_CITE_ISOLATED_IMAGE_DEFINITION_GATE=PASS'
