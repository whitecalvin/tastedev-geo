$ErrorActionPreference = 'Stop'
$file = Join-Path (Split-Path $PSScriptRoot -Parent) 'packaging/windows/register-packaged-services.ps1'
$tokens = $null; $errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($file, [ref]$tokens, [ref]$errors)
if ($errors.Count) { throw 'Installer syntax failed' }
$function = $ast.Find({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Assert-ServiceOwnership' }, $true)
Invoke-Expression $function.Extent.Text
$installPath = 'D:\owned install'; $dataPath = 'D:\owned data'; $IsolationId = 'qa-20261014'
$script:exists = $true; $script:command = ''; $script:parameters = $null
function Get-Service { param($Name, $ErrorAction) if ($script:exists) { [pscustomobject]@{Name=$Name} } }
function Get-CimInstance { param($ClassName, $Filter, $ErrorAction) [pscustomobject]@{PathName=$script:command} }
function Get-ItemProperty { param($LiteralPath, $ErrorAction) $script:parameters }
function Assert-Rejected([string]$Name) {
    $rejected = $false
    try { Assert-ServiceOwnership $Name } catch { $rejected = $_.Exception.Message -like 'Service ownership does not match*' }
    if (-not $rejected) { throw "Foreign service accepted: $Name" }
}
$script:exists = $false; Assert-ServiceOwnership 'tastegeo-server-qa-20261014'
$script:exists = $true
foreach ($role in @('server', 'admin')) {
    $script:command = '"D:\owned install\tastegeo-service.exe" __windows-service "D:\owned data\services\' + $role + '.json"'
    Assert-ServiceOwnership ('tastegeo-' + $role + '-qa-20261014')
    $script:command = '"D:\other\tastegeo-service.exe" __windows-service "D:\other\services\' + $role + '.json"'
    Assert-Rejected ('tastegeo-' + $role + '-qa-20261014')
}
$IsolationId = $null; $script:command = 'foreign.exe'
$script:parameters = [pscustomobject]@{Application='D:\owned install\tastegeo-server.exe'}
Assert-ServiceOwnership 'tastegeo_server_0_2_3'
$script:parameters.Application = 'D:\foreign\tastegeo-server.exe'
Assert-Rejected 'tastegeo_server_0_2_3'
Assert-Rejected 'tastegeo-server'
$nodePath = (Get-Command node.exe).Source
$script:parameters = [pscustomobject]@{Application=$nodePath;AppDirectory='D:\owned install\admin';AppParameters='--env-file="D:\owned data\config\admin.env" "D:\owned install\admin\server.js"'}
Assert-ServiceOwnership 'tastegeo_admin_0_2_3'
$script:parameters.AppDirectory = 'D:\foreign\admin'
Assert-Rejected 'tastegeo_admin_0_2_3'
$script:parameters.AppDirectory = 'D:\owned install\admin'
$script:parameters.AppParameters += ' --foreign'
Assert-Rejected 'tastegeo_admin_0_2_3'
$text = Get-Content $file -Raw
if ($text.IndexOf('foreach ($candidate in $candidates)') -gt $text.IndexOf("if (`$Action -eq 'Uninstall')")) { throw 'Ownership preflight must precede uninstall' }
if (-not $text.Contains('if ($IsolationId) { return }')) { throw 'Isolation must not enumerate legacy mutations' }
Write-Output 'PACKAGED_SERVICE_OWNERSHIP=PASS (absent, owned/foreign server/admin, legacy, argument refusal, preflight order)'
