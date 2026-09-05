param([string]$Dockerfile = (Join-Path $PSScriptRoot '..\Dockerfile'))

$ErrorActionPreference = 'Stop'
$body = Get-Content -LiteralPath $Dockerfile -Raw -Encoding UTF8
$failures = [Collections.Generic.List[string]]::new()

function Require-Match([string]$Pattern, [string]$Code) {
    if ($body -notmatch $Pattern) { $failures.Add($Code) }
}

Require-Match '(?mi)^FROM\s+\S+\s+AS\s+builder\s*$' 'missing-builder-stage'
Require-Match '(?mi)^FROM\s+\S+\s+AS\s+runtime\s*$' 'missing-runtime-stage'
Require-Match '(?mi)^RUN\s+cargo\s+build\s+--locked\s+--release\s+--package\s+server\s*$' 'unlocked-or-nonrelease-build'
Require-Match '(?mi)^USER\s+[1-9][0-9]*:[1-9][0-9]*\s*$' 'runtime-user-not-numeric-nonroot'
$curlHealth = $body -match '(?mi)^HEALTHCHECK\b[^\r\n]*\["curl"[^\r\n]*/health/ready[^\r\n]*$'
$embeddedHealth = $body -match '(?mi)^HEALTHCHECK\b[^\r\n]*\["/usr/local/bin/geoserver-rs",\s*"--health-check"\][^\r\n]*$'
if (-not $curlHealth -and -not $embeddedHealth) {
    $failures.Add('readiness-healthcheck-missing')
}
Require-Match '(?mi)^ENTRYPOINT\s+\["/usr/local/bin/geoserver-rs"\]\s*$' 'exec-entrypoint-missing'
Require-Match '(?mi)^COPY\s+--from=builder\s+/build/LICENSE\.md\s+/usr/share/licenses/tastegeo/LICENSE\.md\s*$' 'runtime-license-missing'
Require-Match '(?mi)^COPY\s+--from=builder\s+/build/NOTICE\.md\s+/usr/share/licenses/tastegeo/NOTICE\.md\s*$' 'runtime-notice-missing'

if ($body -match '(?mi)^\s*(?:ARG|ENV)\s+[^\r\n]*(?:PASSWORD|TOKEN|SECRET|POSTGIS_URL)') {
    $failures.Add('secret-declaration-in-image')
}
if ($body -match '(?mi)^\s*USER\s+(?:0|root)(?::|\s|$)') {
    $failures.Add('root-runtime-user')
}
if ($failures.Count -gt 0) {
    foreach ($failure in $failures | Sort-Object -Unique) {
        Write-Output "CONTAINER_CONTRACT_FAILURE=$failure"
    }
    exit 2
}

Write-Output 'CONTAINER_CONTRACT_STATIC=PASS'
Write-Output 'CONTAINER_RUNTIME_REHEARSAL=NOT_RUN'
