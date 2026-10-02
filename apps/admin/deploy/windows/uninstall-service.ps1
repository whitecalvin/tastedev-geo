$ErrorActionPreference = "Stop"

$serviceExecutable = Join-Path $PSScriptRoot "TasteGeoAdmin.exe"
if (-not (Test-Path -LiteralPath $serviceExecutable -PathType Leaf)) {
  throw "WinSW executable not found at $serviceExecutable"
}

& $serviceExecutable stop
& $serviceExecutable uninstall
if ($LASTEXITCODE -ne 0) { throw "TasteGeo Admin service removal failed." }

Write-Output "TasteGeo Admin Windows service stopped and removed."
