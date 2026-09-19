param()

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$templatePath = Join-Path $PSScriptRoot 'wfs20-cite-isolated\01-init-user.sh.template'
$starterPath = Join-Path $PSScriptRoot 'start-wfs20-cite-attempt-postgis.ps1'
$materializerPath = Join-Path $PSScriptRoot 'materialize-wfs10-cite-postgis-profile.ps1'
$overridePath = Join-Path $PSScriptRoot 'wfs20-cite-isolated\compose.attempt.override.yml'
if (-not (Test-Path -LiteralPath $templatePath -PathType Leaf)) {
    throw 'WFS 2.0 PostGIS initializer template is missing'
}
if (-not (Test-Path -LiteralPath $starterPath -PathType Leaf)) {
    throw 'WFS 2.0 PostGIS attempt starter is missing'
}
foreach ($path in @($materializerPath, $overridePath)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw 'combined OGC PostGIS profile input is missing'
    }
}
$item = Get-Item -LiteralPath $templatePath -Force
if ($item.LinkType -or $item.Length -le 0 -or $item.Length -gt 16KB) {
    throw 'WFS 2.0 PostGIS initializer template is invalid'
}
$bytes = [IO.File]::ReadAllBytes($item.FullName)
try {
    if ($bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and
        $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) {
        throw 'WFS 2.0 PostGIS initializer template has a UTF-8 BOM'
    }
    $text = [Text.Encoding]::UTF8.GetString($bytes)
} finally {
    [Array]::Clear($bytes, 0, $bytes.Length)
}
if ($text.Contains("`r", [StringComparison]::Ordinal)) {
    throw 'WFS 2.0 PostGIS initializer template is not LF-only'
}
foreach ($required in @(
    'CREATE USER cite PASSWORD ''${TASTEGEO_POSTGIS_PASSWORD}'';',
    'CREATE DATABASE cite_wfs20 OWNER cite;',
    '--dbname "$DB_NAME"',
    'CREATE EXTENSION IF NOT EXISTS postgis;',
    'GRANT ALL ON SCHEMA public TO cite;'
)) {
    if (-not $text.Contains($required, [StringComparison]::Ordinal)) {
        throw 'WFS 2.0 PostGIS initializer contract is incomplete'
    }
}
if ($text.Contains('template_postgis', [StringComparison]::OrdinalIgnoreCase) -or
    ([regex]::Matches($text, '\$\{TASTEGEO_POSTGIS_PASSWORD\}').Count -ne 1)) {
    throw 'WFS 2.0 PostGIS initializer contains an unsafe template or placeholder contract'
}
$createDatabase = $text.IndexOf('CREATE DATABASE cite_wfs20 OWNER cite;',
    [StringComparison]::Ordinal)
$connectDatabase = $text.IndexOf('--dbname "$DB_NAME"', [StringComparison]::Ordinal)
$createExtension = $text.IndexOf('CREATE EXTENSION IF NOT EXISTS postgis;',
    [StringComparison]::Ordinal)
if ($createDatabase -lt 0 -or $connectDatabase -le $createDatabase -or
    $createExtension -le $connectDatabase) {
    throw 'WFS 2.0 PostGIS initializer ordering is invalid'
}

$starter = Get-Content -LiteralPath $starterPath -Raw -Encoding UTF8
if (-not $starter.Contains("database_name = 'cite_wfs20'", [StringComparison]::Ordinal)) {
    throw 'WFS 2.0 PostGIS runtime metadata omits the preflight database binding'
}
if (-not $starter.Contains("Join-Path `$repositoryRoot '.env'", [StringComparison]::Ordinal) -or
    $starter.Contains("Join-Path `$repositoryRoot '..\.env'", [StringComparison]::Ordinal)) {
    throw 'WFS 2.0 PostGIS launcher does not bind .env to the repository root'
}
foreach ($required in @(
        'materialize-wfs10-cite-postgis-profile.ps1',
        'd0bb39e8162b7f59fbda106c6c27d9be95712e0de97d314304763a750069b9f8',
        'TASTEGEO_WFS10_PROFILE_SCRIPT',
        'wfs10_profile_inventory_verified',
        'ATTEMPT${AttemptNumber}_WFS10_PROFILE_INVENTORY=PASS'
    )) {
    if (-not $starter.Contains($required, [StringComparison]::Ordinal)) {
        throw "combined OGC PostGIS profile contract is incomplete: $required"
    }
}
$override = Get-Content -LiteralPath $overridePath -Raw -Encoding UTF8
if (-not $override.Contains(
        '${TASTEGEO_WFS10_PROFILE_SCRIPT:?WFS 1.0 profile SQL is required}:/docker-entrypoint-initdb.d/04-wfs10-profile.sql:ro',
        [StringComparison]::Ordinal)) {
    throw 'combined OGC PostGIS profile Compose mount is missing'
}
& pwsh -NoProfile -File $materializerPath -SourceSql 'unused' -DestinationSql 'unused' `
    -ExpectedSourceSha256 ('0' * 64) -SelfTest
if ($LASTEXITCODE -ne 0) { throw 'WFS 1.0 profile materializer self-test failed' }

$temporary = Join-Path ([IO.Path]::GetTempPath()) `
    ('tastegeo-wfs20-init-' + [guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($temporary) | Out-Null
try {
    $password = [Convert]::ToBase64String(
        [Security.Cryptography.RandomNumberGenerator]::GetBytes(36)
    ).TrimEnd('=').Replace('+', 'A').Replace('/', 'B')
    $materialized = $text.Replace('${TASTEGEO_POSTGIS_PASSWORD}', $password,
        [StringComparison]::Ordinal)
    $credential = [Text.RegularExpressions.Regex]::Match($materialized,
        "CREATE USER\s+([A-Za-z_][A-Za-z0-9_]*)\s+PASSWORD\s+'([^']+)';",
        [Text.RegularExpressions.RegexOptions]::IgnoreCase)
    if (-not $credential.Success -or $credential.Groups[1].Value -cne 'cite' -or
        $credential.Groups[2].Value -cne $password -or
        $materialized.Contains('${TASTEGEO_POSTGIS_PASSWORD}',
            [StringComparison]::Ordinal)) {
        throw 'WFS 2.0 PostGIS initializer materialization is invalid'
    }
    $path = Join-Path $temporary '01-init-user.sh'
    [IO.File]::WriteAllText($path, $materialized, [Text.UTF8Encoding]::new($false))
    if ((Get-Item -LiteralPath $path).Length -le 0) {
        throw 'WFS 2.0 PostGIS initializer materialization is empty'
    }
} finally {
    $password = $null
    $materialized = $null
    if ([IO.Directory]::Exists($temporary)) { [IO.Directory]::Delete($temporary, $true) }
}

Write-Output 'WFS20_CITE_POSTGIS_INITIALIZER_STATIC_TEST=PASS'
