$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$install = Join-Path $root 'tools\install-windows-product-services.ps1'
$remove = Join-Path $root 'tools\remove-windows-product-services.ps1'

foreach ($path in @($install, $remove)) {
    $tokens = $null
    $errors = $null
    [Management.Automation.Language.Parser]::ParseFile(
        $path, [ref]$tokens, [ref]$errors) | Out-Null
    if ($errors.Count -ne 0) { throw 'Windows product service script syntax failed' }
}

$installText = Get-Content -LiteralPath $install -Raw -Encoding UTF8
$removeText = Get-Content -LiteralPath $remove -Raw -Encoding UTF8
$requiredInstallContracts = @(
    "`$serverServiceName = 'tastegeo-server'",
    "`$adminServiceName = 'tastegeo-admin'",
    'DependOnService',
    'NT AUTHORITY\LocalService',
    'SERVICE_AUTO_START',
    'AppStopMethodConsole',
    'GEOSERVER_RS_CONFIG_FILE',
    '127.0.0.1',
    'AppEnvironmentExtra',
    'administrator token required'
)
foreach ($contract in $requiredInstallContracts) {
    if (-not $installText.Contains($contract)) {
        throw 'Windows product service install contract is incomplete'
    }
}
foreach ($contract in @('tastegeo_admin_', 'tastegeo_server_',
        'ownership does not match', 'administrator token required')) {
    if (-not $removeText.Contains($contract)) {
        throw 'Windows product service removal contract is incomplete'
    }
}
if ($installText -match '(?im)Write-(Output|Host).*EnvironmentEntries') {
    throw 'environment entries must not be emitted'
}

Write-Output 'WINDOWS_PRODUCT_SERVICE_CONTRACT=PASS'
