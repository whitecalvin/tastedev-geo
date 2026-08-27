param()

$ErrorActionPreference = 'Stop'
$runner = Join-Path $PSScriptRoot 'test-windows-native-runtime.ps1'
if (-not (Test-Path -LiteralPath $runner -PathType Leaf)) {
    throw 'Windows native runtime runner is missing'
}
$text = Get-Content -LiteralPath $runner -Raw -Encoding UTF8
foreach ($token in @(
        'GEOSERVER_RS_CONFIG_FILE', 'WorkingDirectory', 'Get-SafeEnvironment',
        'configured_sensitive_value_materialized', 'release_evidence = $false',
        'source_clean', 'health_ready', 'wms_capabilities', 'Remove-Item',
        'Stop-Process', 'CreateNew')) {
    if (-not $text.Contains($token, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Windows native runtime policy token missing: $token"
    }
}
if ($text -match '(?i)Write-(?:Output|Host).*POSTGIS_URL' -or
    $text -match '(?i)Write-(?:Output|Host).*AUTHORIZATION') {
    throw 'Windows native runtime runner can print a private setting'
}
Write-Output 'WINDOWS_NATIVE_RUNTIME_POLICY=PASS'
