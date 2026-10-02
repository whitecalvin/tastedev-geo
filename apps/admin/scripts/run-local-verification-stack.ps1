$ErrorActionPreference = "Stop"

& (Join-Path $PSScriptRoot "start-local-stack.ps1")
$statePath = Join-Path (Split-Path -Parent $PSScriptRoot) ".runtime\local-stack.json"
$state = Get-Content -Raw -LiteralPath $statePath | ConvertFrom-Json

try {
  Wait-Process -Id ([int]$state.adminPid)
} finally {
  & (Join-Path $PSScriptRoot "stop-local-stack.ps1")
}
