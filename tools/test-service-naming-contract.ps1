$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$scripts = @('packaging/windows/register-service.ps1', 'packaging/windows/unregister-service.ps1',
    'packaging/windows/register-packaged-services.ps1', 'tools/install-windows-product-services.ps1',
    'tools/remove-windows-product-services.ps1')
foreach ($relative in $scripts) {
    $tokens = $null; $errors = $null
    [void][Management.Automation.Language.Parser]::ParseFile((Join-Path $root $relative), [ref]$tokens, [ref]$errors)
    if ($errors.Count) { throw "Syntax: $relative" }
}
foreach ($relative in @('packaging/windows/register-service.ps1','packaging/windows/unregister-service.ps1')) {
    if (!(Get-Content (Join-Path $root $relative) -Raw).Contains("`$ServiceName = 'tastegeo-server'")) { throw "Legacy default remains: $relative" }
}
$linux = Get-Content (Join-Path $root 'scripts/package-linux-release.sh') -Raw
foreach ($name in @('tastegeo-server','tastegeo-admin')) {
    if ($linux -notmatch ("printf '%s\\n' '" + [regex]::Escape($name) + "'")) { throw "Linux metadata missing: $name" }
}
$packaged = Get-Content (Join-Path $root 'packaging/windows/register-packaged-services.ps1') -Raw
foreach ($contract in @("Read-ServiceName `$serverNameFile 'tastegeo-server'", "Read-ServiceName `$adminNameFile 'tastegeo-admin'", 'Legacy TasteGeo service ownership')) {
    if (!$packaged.Contains($contract)) { throw 'Windows packaged naming/legacy ownership contract missing' }
}
$manual = Get-Content (Join-Path $root 'packaging/linux/install-daemon.sh') -Raw
if (!$manual.Contains('systemctl enable tastegeo-server.service') -or !$manual.Contains('Legacy service ownership mismatch')) { throw 'Linux manual migration contract missing' }
Write-Output 'GEO_CROSS_PLATFORM_SERVICE_NAMING=PASS'
