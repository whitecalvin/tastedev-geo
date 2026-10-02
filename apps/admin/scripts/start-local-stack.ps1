param(
  [switch] $Production
)

$ErrorActionPreference = "Stop"

$projectRoot = Split-Path -Parent $PSScriptRoot
$serverRoot = "D:\works\projects\GXSOFT\GEOSERVER\sources\v1.0\geoserver-rust"
$rustRoot = Join-Path $serverRoot "rust"
$runtimeRoot = Join-Path $projectRoot ".runtime"
$statePath = Join-Path $runtimeRoot "local-stack.json"
$authStatePath = Join-Path $runtimeRoot "local-auth.json"
$credentialPath = Join-Path $runtimeRoot "initial-admin-credentials.txt"

function ConvertTo-Base64Url([byte[]] $bytes) {
  return [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')
}

function New-RandomToken([int] $length) {
  $bytes = [byte[]]::new($length)
  [System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
  return ConvertTo-Base64Url $bytes
}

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

New-Item -ItemType Directory -Force -Path $runtimeRoot | Out-Null

if (Test-Path -LiteralPath $statePath) {
  $existing = Get-Content -Raw -LiteralPath $statePath | ConvertFrom-Json
  if ((Test-TrackedProcess $existing.adminPid $existing.adminStartTicks) -and
      (Test-TrackedProcess $existing.serverPid $existing.serverStartTicks)) {
    Write-Output "TasteGeo local stack is already running."
    exit 0
  }
  Remove-Item -LiteralPath $statePath
}

$dataDirLine = Get-Content (Join-Path $serverRoot ".env") |
  Where-Object { $_ -match "^\s*GEOSERVER_DATA_DIR\s*=" } |
  Select-Object -First 1
if (-not $dataDirLine) {
  throw "GEOSERVER_DATA_DIR is not configured"
}

$dataDirValue = ($dataDirLine -split "=", 2)[1].Trim().Trim('"').Trim("'")
$readerCredential = New-RandomToken 32
$adminCredential = New-RandomToken 32

$env:GEOSERVER_DATA_DIR = $dataDirValue
$env:GEOSERVER_RS_LISTEN_ADDRESS = "127.0.0.1:8081"
$env:GEOSERVER_RS_BEARER_TOKEN = $readerCredential
$env:GEOSERVER_RS_ADMIN_BEARER_TOKEN = $adminCredential

$serverProcess = Start-Process `
  -FilePath (Join-Path $rustRoot "target\debug\server.exe") `
  -WorkingDirectory $rustRoot `
  -WindowStyle Hidden `
  -RedirectStandardOutput (Join-Path $runtimeRoot "tastegeo-rust.stdout.log") `
  -RedirectStandardError (Join-Path $runtimeRoot "tastegeo-rust.stderr.log") `
  -PassThru

$env:TASTEGEO_BASE_URL = "http://127.0.0.1:8081"
$env:TASTEGEO_AUTH_MODE = "bearer"
$env:TASTEGEO_BEARER_TOKEN = $adminCredential
$env:TASTEGEO_REQUEST_TIMEOUT_MS = "60000"

if (Test-Path -LiteralPath $authStatePath) {
  $localAuth = Get-Content -Raw -LiteralPath $authStatePath | ConvertFrom-Json
} else {
  $password = "Tg-$(New-RandomToken 24)"
  $salt = [byte[]]::new(16)
  [System.Security.Cryptography.RandomNumberGenerator]::Fill($salt)
  $derived = [System.Security.Cryptography.Rfc2898DeriveBytes]::Pbkdf2(
    $password,
    $salt,
    310000,
    [System.Security.Cryptography.HashAlgorithmName]::SHA256,
    32
  )
  $localAuth = [pscustomobject]@{
    username = "admin"
    passwordHash = "pbkdf2-sha256`$310000`$$(ConvertTo-Base64Url $salt)`$$(ConvertTo-Base64Url $derived)"
    sessionSecret = New-RandomToken 48
  }
  $localAuth | ConvertTo-Json | Set-Content -LiteralPath $authStatePath
  @(
    "TasteGeo Admin local development credentials"
    "Username: $($localAuth.username)"
    "Password: $password"
  ) | Set-Content -LiteralPath $credentialPath
}

$env:TASTEGEO_ADMIN_USERNAME = $localAuth.username
$env:TASTEGEO_ADMIN_PASSWORD_HASH = $localAuth.passwordHash
$env:TASTEGEO_ADMIN_SESSION_SECRET = $localAuth.sessionSecret
$env:TASTEGEO_ADMIN_DISPLAY_NAME = "로컬 관리자"

$adminScript = if ($Production) { "start:standalone" } else { "dev" }
$adminProcess = Start-Process `
  -FilePath "npm.cmd" `
  -ArgumentList "run", $adminScript `
  -WorkingDirectory $projectRoot `
  -WindowStyle Hidden `
  -RedirectStandardOutput (Join-Path $runtimeRoot "tastegeo-admin.stdout.log") `
  -RedirectStandardError (Join-Path $runtimeRoot "tastegeo-admin.stderr.log") `
  -PassThru

@{
  adminPid = $adminProcess.Id
  adminStartTicks = $adminProcess.StartTime.ToUniversalTime().Ticks
  serverPid = $serverProcess.Id
  serverStartTicks = $serverProcess.StartTime.ToUniversalTime().Ticks
  adminMode = if ($Production) { "standalone" } else { "development" }
  startedAt = [DateTimeOffset]::Now.ToString("O")
} | ConvertTo-Json | Set-Content -LiteralPath $statePath

$ready = $false
$startupFailure = $null
for ($attempt = 0; $attempt -lt 60; $attempt++) {
  if ($serverProcess.HasExited) {
    $startupFailure = "TasteGeo-Rust exited before readiness (exit code $($serverProcess.ExitCode)). Check native runtime dependencies."
    break
  }
  if ($adminProcess.HasExited) {
    $startupFailure = "TasteGeo Admin exited before readiness (exit code $($adminProcess.ExitCode))."
    break
  }
  try {
    $adminHealth = Invoke-WebRequest -Uri "http://localhost:3000/api/health" -UseBasicParsing -TimeoutSec 2
    $serverHealth = Invoke-WebRequest -Uri "http://127.0.0.1:8081/health/ready" -UseBasicParsing -TimeoutSec 2
    if ($adminHealth.StatusCode -eq 200 -and $serverHealth.StatusCode -eq 200) {
      $ready = $true
      break
    }
  } catch {
    Start-Sleep -Seconds 1
  }
}

if (-not $ready) {
  Stop-TrackedTree $adminProcess.Id $adminProcess.StartTime.ToUniversalTime().Ticks
  Stop-TrackedProcess $serverProcess.Id $serverProcess.StartTime.ToUniversalTime().Ticks
  Remove-Item -LiteralPath $statePath -ErrorAction SilentlyContinue
  if ($startupFailure) { throw $startupFailure }
  throw "TasteGeo local stack did not become ready"
}

Write-Output "TasteGeo local stack ($adminScript) is running at http://localhost:3000/login"
Write-Output "Local login credentials: $credentialPath"
