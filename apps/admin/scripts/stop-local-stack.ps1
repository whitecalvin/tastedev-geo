$ErrorActionPreference = "Stop"

$projectRoot = Split-Path -Parent $PSScriptRoot
$statePath = Join-Path $projectRoot ".runtime\local-stack.json"

function Test-TrackedProcess($trackedProcessId, $startTicks) {
  if (-not $trackedProcessId -or -not $startTicks) { return $false }
  $process = Get-Process -Id ([int]$trackedProcessId) -ErrorAction SilentlyContinue
  return $process -and $process.StartTime.ToUniversalTime().Ticks -eq [long]$startTicks
}

function Stop-TrackedProcess($trackedProcessId, $startTicks) {
  if (Test-TrackedProcess $trackedProcessId $startTicks) {
    Stop-Process -Id ([int]$trackedProcessId) -ErrorAction SilentlyContinue
  }
}

function Stop-TrackedTree($trackedProcessId, $startTicks) {
  if (Test-TrackedProcess $trackedProcessId $startTicks) {
    & taskkill.exe /PID ([int]$trackedProcessId) /T /F 2>$null | Out-Null
  }
}

if (-not (Test-Path -LiteralPath $statePath)) {
  Write-Output "TasteGeo local stack state was not found."
  exit 0
}

$state = Get-Content -Raw -LiteralPath $statePath | ConvertFrom-Json
Stop-TrackedTree $state.adminPid $state.adminStartTicks
Stop-TrackedProcess $state.serverPid $state.serverStartTicks
Remove-Item -LiteralPath $statePath
Write-Output "TasteGeo local stack stopped."
