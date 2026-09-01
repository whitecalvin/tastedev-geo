param()

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$install = Join-Path $PSScriptRoot 'install-windows-native-service.ps1'
$remove = Join-Path $PSScriptRoot 'remove-windows-native-service.ps1'
$qualify = Join-Path $PSScriptRoot 'qualify-windows-native-service.ps1'
$config = Join-Path $root 'docs\native-config.example.json'

foreach ($path in @($install, $remove, $qualify, $config)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "Windows native service asset missing: $([IO.Path]::GetFileName($path))"
    }
}

$installText = Get-Content -LiteralPath $install -Raw -Encoding UTF8
$removeText = Get-Content -LiteralPath $remove -Raw -Encoding UTF8
$qualifyText = Get-Content -LiteralPath $qualify -Raw -Encoding UTF8
foreach ($token in @(
        '[switch]$Apply', 'IsInRole', 'LocalService', 'GEOSERVER_RS_CONFIG_FILE',
        'AppDirectory', 'AppExit', 'Restart', 'Test-Path', 'Get-Service')) {
    if (-not $installText.Contains($token, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Windows service installer policy token missing: $token"
    }
}
foreach ($token in @('[switch]$Apply', 'IsInRole', 'ImagePath', 'remove', 'Get-Service')) {
    if (-not $removeText.Contains($token, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Windows service remover policy token missing: $token"
    }
}
if ($installText -match '(?im)^\s*(?:sc(?:\.exe)?|nssm)\s+(?:create|install)\b' -or
    $removeText -match '(?im)^\s*(?:sc(?:\.exe)?|nssm)\s+(?:delete|remove)\b') {
    throw 'Windows service mutation is not guarded by an explicit invocation boundary'
}
foreach ($token in @('[switch]$Apply', 'Wait-OwnedApplicationProcess', 'ParentProcessId',
        'ExecutablePath', 'OrdinalIgnoreCase', 'Queue[uint32]', 'HashSet[uint32]',
        'visited.Count -lt 64', 'Get-ExactCandidateProcessIds',
        'qualification candidate is already running', 'serviceHostProcessId', 'Stop-Process', 'Wait-Ready',
        'qualification requires clean source', 'qualification_runner_sha256',
        'release_evidence = $false', 'acl_write_denial_observed = $false',
        'application_graceful_exit_code_observed = $false')) {
    if (-not $qualifyText.Contains($token, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Windows service qualification token missing: $token"
    }
}

$document = Get-Content -LiteralPath $config -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 10
if ([int]$document.schema_version -ne 1 -or
    [string]::IsNullOrWhiteSpace([string]$document.data_dir) -or
    [string]::IsNullOrWhiteSpace([string]$document.tile_cache_dir) -or
    [string]::IsNullOrWhiteSpace([string]$document.state_path)) {
    throw 'native configuration example is incomplete'
}
$serialized = Get-Content -LiteralPath $config -Raw -Encoding UTF8
if ($serialized -match '(?i)password|token|authorization|connection[_-]?string') {
    throw 'native configuration example contains a secret-bearing field'
}

Write-Output 'WINDOWS_NATIVE_SERVICE_POLICY=PASS'
