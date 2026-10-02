$ErrorActionPreference = "Stop"

$deployRoot = $PSScriptRoot
$projectRoot = Resolve-Path (Join-Path $deployRoot "..\..")
$serviceExecutable = Join-Path $deployRoot "TasteGeoAdmin.exe"
$standaloneServer = Join-Path $projectRoot ".next\standalone\server.js"

if (-not (Test-Path -LiteralPath $serviceExecutable -PathType Leaf)) {
  throw "Place the WinSW executable at $serviceExecutable before installation."
}
if (-not (Test-Path -LiteralPath $standaloneServer -PathType Leaf)) {
  throw "Standalone output is missing. Run npm ci and npm run build first."
}

& $serviceExecutable install
if ($LASTEXITCODE -ne 0) { throw "TasteGeo Admin service installation failed." }
& $serviceExecutable start
if ($LASTEXITCODE -ne 0) { throw "TasteGeo Admin service start failed." }

Write-Output "TasteGeo Admin Windows service installed and started."
