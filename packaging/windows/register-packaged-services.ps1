[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidateSet('Install', 'Uninstall')]
    [string]$Action,

    [string]$InstallRoot = $PSScriptRoot,

    [string]$DataRoot = (Join-Path $env:ProgramData 'tastegeo'),

    [ValidatePattern('^[a-z0-9][a-z0-9-]{2,31}$')]
    [string]$IsolationId,

    [ValidateRange(1024, 65535)]
    [int]$AdminPort = 6740,

    [ValidatePattern('^127\.0\.0\.1:[0-9]{4,5}$')]
    [string]$ServerListen = '127.0.0.1:8081'
)

# TASTEGEO 설치본의 Windows 서비스 두 개를 등록 · 해제한다. MSI(WiX CustomAction) · NSIS(nsExec) 설치 프로그램이 부르고,
# ZIP 을 푼 폴더에서는 관리자 PowerShell 로 직접 부른다: .\register-packaged-services.ps1 -Action Install
#
#   tastegeo-server  "tastegeo-service.exe" __windows-service services\server.json → tastegeo-server.exe
#   tastegeo-admin   "tastegeo-service.exe" __windows-service services\admin.json  → node.exe admin\server.js
#
# 처음 설치하면 %ProgramData%\tastegeo 아래에 설정(native.json · server.env · admin.env)을 만들고, 서버와 관리자 웹이
# 서로 쓰는 bearer 토큰과 첫 관리자 비밀번호(setup\initial-admin-password, 관리자만 읽음)를 새로 만든다.
# 이미 있는 설정은 건드리지 않는다(업그레이드 · 재설치). Windows PowerShell 5.1 에서도 돌아야 한다(MSI 가 powershell.exe 로 부른다).

$ErrorActionPreference = 'Stop'

function Assert-Administrator {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw 'TASTEGEO service registration requires an elevated installer.'
    }
}

# 서비스 이름 규칙(tools/cross-platform-release/SERVICE-NAMING.ko.md): taste<제품>-<역할>, 표시 이름도 같고 판 번호가 없다.
# 예전에는 판마다 이름이 달랐다(tastegeo_server_<판> · tastegeo_admin_<판>). 그런 서비스는 설치 · 제거 때 모두 지운다.
function Read-ServiceName([string]$Path, [string]$Expected) {
    $name = (Get-Content -LiteralPath $Path -Raw).Trim()
    if ($name -cne $Expected) {
        throw "Invalid packaged TASTEGEO service name: $name (expected $Expected)"
    }
    return $name
}

function Remove-LegacyServices {
    if ($IsolationId) { return }
    # 옛 ZIP/NSSM 설치가 만든 TasteGeo는 실행 파일 소유권이 맞을 때만 정리한다.
    if (Get-Service -Name 'TasteGeo' -ErrorAction SilentlyContinue) {
        $legacyApplication = [string](Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Services\TasteGeo\Parameters' -Name Application -ErrorAction Stop).Application
        $expectedApplication = Join-Path $installPath 'tastegeo-server.exe'
        if (-not [IO.Path]::IsPathRooted($legacyApplication) -or
            [IO.Path]::GetFullPath($legacyApplication) -ine $expectedApplication) {
            throw 'Legacy TasteGeo service ownership does not match this installation.'
        }
        Remove-PackagedService 'TasteGeo'
    }
    foreach ($pattern in @('tastegeo_admin_*', 'tastegeo_server_*')) {
        foreach ($legacy in @(Get-Service -Name $pattern -ErrorAction SilentlyContinue)) {
            Assert-ServiceOwnership $legacy.Name
            Remove-PackagedService $legacy.Name
        }
    }
}

function Assert-ServiceOwnership([string]$Name) {
    if (-not (Get-Service -Name $Name -ErrorAction SilentlyContinue)) { return }
    $record = Get-CimInstance Win32_Service -Filter "Name='$Name'" -ErrorAction Stop
    $role = if ($Name -match 'admin') { 'admin' } else { 'server' }
    $expectedHost = Join-Path $installPath 'tastegeo-service.exe'
    $expectedSpec = Join-Path (Join-Path $dataPath 'services') ($role + '.json')
    $expectedCommand = '"{0}" __windows-service "{1}"' -f $expectedHost, $expectedSpec
    if ([string]$record.PathName -ieq $expectedCommand) { return }
    # NSSM legacy ownership must include the installation directory for Node too.
    if (-not $IsolationId -and ($Name -eq 'TasteGeo' -or $Name -match '^tastegeo_(admin|server)_')) {
        $parameters = Get-ItemProperty -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Services\$Name\Parameters" -ErrorAction Stop
        if ($role -eq 'server' -and [string]$parameters.Application -ieq (Join-Path $installPath 'tastegeo-server.exe')) { return }
        $nodePath = (Get-Command node.exe -ErrorAction Stop | Select-Object -First 1).Source
        $adminArguments = '^(?:--env-file="[^"]+"\s+)?"' + [regex]::Escape((Join-Path $installPath 'admin\server.js')) + '"$'
        if ($role -eq 'admin' -and [string]$parameters.Application -ieq $nodePath -and
            [string]$parameters.AppDirectory -ieq (Join-Path $installPath 'admin') -and
            [string]$parameters.AppParameters -match $adminArguments) { return }
    }
    throw "Service ownership does not match this installation: $Name"
}

function Set-LocalServiceAccount([string]$Name) {
    # Windows PowerShell 5.1(MSI · NSIS 가 부름)은 빈 문자열 인자를 네이티브 명령에 넘기지 않는다. 그래서
    # sc.exe config <이름> obj= ... password= '' 의 빈 비밀번호가 빠져 sc 가 사용법만 찍고 실패했다(2026-10-03).
    # 서비스 계정은 WMI(Win32_Service.Change)로 바꾼다.
    $service = Get-CimInstance -ClassName Win32_Service -Filter "Name='$Name'"
    if ($null -eq $service) { throw "Service not found: $Name" }
    $result = Invoke-CimMethod -InputObject $service -MethodName Change -Arguments @{
        StartName = 'NT AUTHORITY\LocalService'; StartPassword = ''
    }
    if ($result.ReturnValue -ne 0) {
        throw "Failed to run $Name as NT AUTHORITY\LocalService (Win32_Service.Change returned $($result.ReturnValue))."
    }
}

function Invoke-Sc([string[]]$Arguments) {
    $output = @(& sc.exe @Arguments 2>&1)
    if ($LASTEXITCODE -ne 0) {
        throw "sc.exe $($Arguments -join ' ') failed: $($output -join [Environment]::NewLine)"
    }
}

function Set-ServiceConfiguration([string]$Name, [string]$BinaryPath, [string]$StartMode, [string]$DisplayName) {
    # sc.exe config <이름> binPath= ""C:\Program Files\..." ..." 는 Windows PowerShell 5.1(MSI · NSIS 가 부름)이 값 안의 따옴표를
    # 그대로 넘겨 공백 든 경로가 'C:\Program' 에서 갈라진다(TASTEMAIL 0.1.15 의 schtasks 와 같은 까닭). 업그레이드 때 서비스 경로 ·
    # 시작 방식 · 표시 이름은 WMI(Win32_Service.Change)로 바꾼다. StartMode 는 Automatic · Manual.
    $service = Get-CimInstance -ClassName Win32_Service -Filter "Name='$Name'"
    if ($null -eq $service) { throw "Service not found: $Name" }
    $result = Invoke-CimMethod -InputObject $service -MethodName Change -Arguments @{
        PathName = $BinaryPath; StartMode = $StartMode; DisplayName = $DisplayName
    }
    if ($result.ReturnValue -ne 0) {
        throw "Failed to update service $Name (Win32_Service.Change returned $($result.ReturnValue))."
    }
}

function Remove-PackagedService([string]$Name) {
    Assert-ServiceOwnership $Name
    $service = Get-Service -Name $Name -ErrorAction SilentlyContinue
    if ($null -eq $service) { return }
    if ($service.Status -ne [System.ServiceProcess.ServiceControllerStatus]::Stopped) {
        Stop-Service -Name $Name -Force -ErrorAction SilentlyContinue
        $service.WaitForStatus(
            [System.ServiceProcess.ServiceControllerStatus]::Stopped,
            [TimeSpan]::FromSeconds(30)
        )
    }
    Invoke-Sc @('delete', $Name)
}

function New-RandomToken([int]$ByteCount) {
    $bytes = New-Object byte[] $ByteCount
    $random = [Security.Cryptography.RandomNumberGenerator]::Create()
    try { $random.GetBytes($bytes) } finally { $random.Dispose() }
    return [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')
}

function Write-Utf8Lines([string]$Path, [string[]]$Lines) {
    [IO.File]::WriteAllLines($Path, $Lines, (New-Object Text.UTF8Encoding($false)))
}

function Read-EnvironmentValue([string]$Path, [string]$Name) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $null }
    foreach ($line in Get-Content -LiteralPath $Path -Encoding UTF8) {
        if ($line -match ('^\s*' + [regex]::Escape($Name) + '\s*=\s*(.*)$')) { return $Matches[1].Trim() }
    }
    return $null
}

function Set-Acl-Or-Throw([string]$Path, [string[]]$Grants, [switch]$Replace) {
    $arguments = @($Path)
    if ($Replace) { $arguments += @('/inheritance:r', '/grant:r') } else { $arguments += '/grant' }
    $arguments += $Grants
    & icacls.exe @arguments | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Failed to set TASTEGEO ACL: $Path" }
}

# Data folders are lower case (2026-10-25, every TASTEDEV product). Windows paths ignore case, so
# an install made as %ProgramData%\TASTEGEO keeps working as it is; this only renames it so the
# folder shows as written (two steps: a rename that changes only case is a no-op). Best effort:
# a file held open elsewhere keeps the old spelling until the next install.
function Set-FolderCase([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) { return }
    $existing = Get-Item -LiteralPath $Path
    $want = Split-Path -Leaf $Path
    if ($existing.Name -ceq $want) { return }
    $temporary = "$want.case-$([Guid]::NewGuid().ToString('N').Substring(0, 8))"
    try {
        Rename-Item -LiteralPath $existing.FullName -NewName $temporary
        Rename-Item -LiteralPath (Join-Path $existing.Parent.FullName $temporary) -NewName $want
    } catch {
        Write-Warning "Could not rename $($existing.FullName) to $want (it keeps working as it is): $_"
    }
}

Assert-Administrator
$installPath = [IO.Path]::GetFullPath($InstallRoot)
$dataPath = [IO.Path]::GetFullPath($DataRoot)
if ([IO.Path]::GetPathRoot($installPath) -eq $installPath -or
    [IO.Path]::GetPathRoot($dataPath) -eq $dataPath) {
    throw 'InstallRoot and DataRoot must not be filesystem roots.'
}

$serverNameFile = Join-Path $installPath 'service-name.txt'
$adminNameFile = Join-Path $installPath 'admin-service-name.txt'
foreach ($requiredPath in @($serverNameFile, $adminNameFile)) {
    if (-not (Test-Path -LiteralPath $requiredPath -PathType Leaf)) {
        throw "Packaged service metadata is missing: $requiredPath"
    }
}
$serverServiceName = Read-ServiceName $serverNameFile 'tastegeo-server'
$adminServiceName = Read-ServiceName $adminNameFile 'tastegeo-admin'
if ($IsolationId) {
    if ($dataPath -ieq [IO.Path]::GetFullPath((Join-Path $env:ProgramData 'tastegeo')) -or
        $AdminPort -eq 6740 -or $ServerListen -eq '127.0.0.1:8081') {
        throw 'Isolated installation requires a separate DataRoot and explicit non-production ports.'
    }
    $serverServiceName += '-' + $IsolationId
    $adminServiceName += '-' + $IsolationId
}
# Validate every candidate before any service, configuration or ACL mutation.
$candidates = @($serverServiceName, $adminServiceName)
if (-not $IsolationId) {
    $candidates += 'TasteGeo'
    $candidates += @(Get-Service -Name 'tastegeo_admin_*', 'tastegeo_server_*' -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
}
foreach ($candidate in $candidates) { Assert-ServiceOwnership $candidate }

if ($Action -eq 'Uninstall') {
    Remove-PackagedService $adminServiceName
    Remove-PackagedService $serverServiceName
    Remove-LegacyServices
    Write-Output "TASTEGEO Windows services removed: $serverServiceName, $adminServiceName (settings and data under $dataPath are kept)"
    exit 0
}

$serverExecutable = Join-Path $installPath 'tastegeo-server.exe'
$hostExecutable = Join-Path $installPath 'tastegeo-service.exe'
$adminRoot = Join-Path $installPath 'admin'
$adminServer = Join-Path $adminRoot 'server.js'
$hashScript = Join-Path $installPath 'hash-admin-password.mjs'
$configExample = Join-Path $installPath 'native-config.example.json'
foreach ($requiredPath in @($serverExecutable, $hostExecutable, $adminServer, $hashScript, $configExample)) {
    if (-not (Test-Path -LiteralPath $requiredPath -PathType Leaf)) {
        throw "Required installed TASTEGEO file is missing: $requiredPath"
    }
}

# Node.js 24 — 관리자 웹(Next standalone)을 돌린다. 설치본에 넣지 않는다(TASTEMAIL 과 같다).
$nodeExecutable = (Get-Command node.exe -ErrorAction SilentlyContinue | Select-Object -First 1).Source
if ([string]::IsNullOrWhiteSpace($nodeExecutable)) {
    $nodeExecutable = Join-Path $env:ProgramFiles 'nodejs\node.exe'
}
if (-not (Test-Path -LiteralPath $nodeExecutable -PathType Leaf)) {
    throw 'TASTEGEO admin web requires Node.js >=24.22.2 <25 before service registration (https://nodejs.org).'
}
$runtimeCheck = Join-Path $installPath 'admin/scripts/check-node-runtime.mjs'
if (-not (Test-Path -LiteralPath $runtimeCheck -PathType Leaf)) { throw 'Node runtime policy is missing.' }
& $nodeExecutable $runtimeCheck
if ($LASTEXITCODE -ne 0) { throw 'Node.js >=24.22.2 <25 is required; existing services have not been stopped.' }

# 폴더 — 설정 · 첫 설정은 관리자만 고치고, 데이터 · 캐시 · 상태 · 기록은 서비스 계정(LocalService)이 쓴다.
# Running services must release the old payload before an upgrade is configured.
foreach ($name in @($adminServiceName, $serverServiceName)) {
    $existing = Get-Service -Name $name -ErrorAction SilentlyContinue
    if ($existing -and $existing.Status -ne [System.ServiceProcess.ServiceControllerStatus]::Stopped) {
        Stop-Service -Name $name -ErrorAction Stop
        $existing.WaitForStatus([System.ServiceProcess.ServiceControllerStatus]::Stopped, [TimeSpan]::FromSeconds(30))
    }
}
Set-FolderCase $dataPath
$configurationRoot = Join-Path $dataPath 'config'
$serviceRoot = Join-Path $dataPath 'services'
$logRoot = Join-Path $dataPath 'logs'
$setupRoot = Join-Path $dataPath 'setup'
$dataDirectory = Join-Path $dataPath 'data'
$cacheDirectory = Join-Path $dataPath 'cache'
$stateDirectory = Join-Path $dataPath 'state'
New-Item -ItemType Directory -Path $configurationRoot, $serviceRoot, $logRoot, $setupRoot, $dataDirectory, $cacheDirectory, $stateDirectory -Force | Out-Null
Set-Acl-Or-Throw $configurationRoot @('*S-1-5-18:(OI)(CI)F', '*S-1-5-32-544:(OI)(CI)F', '*S-1-5-19:(OI)(CI)RX') -Replace
Set-Acl-Or-Throw $setupRoot @('*S-1-5-18:(OI)(CI)F', '*S-1-5-32-544:(OI)(CI)F') -Replace
foreach ($writable in @($dataDirectory, $cacheDirectory, $stateDirectory, $logRoot)) {
    Set-Acl-Or-Throw $writable @('*S-1-5-19:(OI)(CI)M')
}

# 서버 설정(native.json) — 처음 한 번만. 데이터 디렉터리는 비어 있어도 서버가 읽기 전용으로 뜬다.
$nativeConfig = Join-Path $configurationRoot 'native.json'
if (-not (Test-Path -LiteralPath $nativeConfig -PathType Leaf)) {
    $config = Get-Content -LiteralPath $configExample -Raw | ConvertFrom-Json
    $config.data_dir = $dataDirectory
    $config.tile_cache_dir = $cacheDirectory
    $config.state_path = Join-Path $stateDirectory 'runtime-state.json'
    $config.listen_address = $ServerListen
    $config.online_resource = "http://$ServerListen/ows"
    [IO.File]::WriteAllText($nativeConfig, ($config | ConvertTo-Json -Depth 10), (New-Object Text.UTF8Encoding($false)))
}

# 샘플 데이터 — GeoServer 처럼 처음 설치 때 빈 data 폴더에 topp · sf · tiger · nurc · ne 워크스페이스를 넣는다.
# 이미 쓰던 서버(상태 파일이 있거나 data 폴더에 무엇이든 있으면)는 건드리지 않는다. 필요 없으면 관리 콘솔에서 워크스페이스를 지운다.
$sampleData = Join-Path $installPath 'sample-data'
$runtimeState = Join-Path $stateDirectory 'runtime-state.json'
if ((Test-Path -LiteralPath $sampleData -PathType Container) -and
    -not (Test-Path -LiteralPath $runtimeState) -and
    -not (Get-ChildItem -LiteralPath $dataDirectory -Force | Select-Object -First 1)) {
    Copy-Item -Path (Join-Path $sampleData '*') -Destination $dataDirectory -Recurse -Force
}

# 서버 환경 — 읽기 토큰과 관리 토큰. 관리자 웹은 관리 토큰으로 REST 를 부른다.
$serverEnvironment = Join-Path $configurationRoot 'server.env'
if (-not (Test-Path -LiteralPath $serverEnvironment -PathType Leaf)) {
    Write-Utf8Lines $serverEnvironment @(
        '# TASTEGEO server environment. Generated by the installer; keep this file private.'
        "GEOSERVER_RS_CONFIG_FILE=$nativeConfig"
        "GEOSERVER_RS_BEARER_TOKEN=$(New-RandomToken 32)"
        "GEOSERVER_RS_ADMIN_BEARER_TOKEN=$(New-RandomToken 32)"
    )
}
$adminBearer = Read-EnvironmentValue $serverEnvironment 'GEOSERVER_RS_ADMIN_BEARER_TOKEN'
# 마이그레이션 보고 — 관리 콘솔(시스템 › 마이그레이션)이 이 폴더 아래에 복사한 GeoServer data_dir 를 분석한다.
$migrationRoot = Join-Path $dataPath 'migration'
New-Item -ItemType Directory -Force -Path $migrationRoot | Out-Null
if ($null -eq (Read-EnvironmentValue $serverEnvironment 'TASTEGEO_MIGRATION_ROOT')) {
    [IO.File]::AppendAllText($serverEnvironment, "TASTEGEO_MIGRATION_ROOT=$migrationRoot`r`n", (New-Object Text.UTF8Encoding($false)))
}
# 관리 콘솔의 「샘플 넣기」 — 설치 폴더의 GeoServer 샘플(읽기 전용)을 쓰는 중인 서버에도 등록한다.
if ((Test-Path -LiteralPath $sampleData -PathType Container) -and
    $null -eq (Read-EnvironmentValue $serverEnvironment 'TASTEGEO_SAMPLE_DATA_DIR')) {
    [IO.File]::AppendAllText($serverEnvironment, "TASTEGEO_SAMPLE_DATA_DIR=$sampleData`r`n", (New-Object Text.UTF8Encoding($false)))
}

# 관리자 웹 환경 — 첫 관리자 비밀번호는 setup\initial-admin-password 에만 평문으로 남는다(관리자만 읽음).
$adminEnvironment = Join-Path $configurationRoot 'admin.env'
$initialPasswordFile = Join-Path $setupRoot 'initial-admin-password'
# 화면(시스템 › 관리자 계정)에서 바꾼 비밀번호의 해시 — 관리자 웹(LocalService)이 고칠 수 있는 state 폴더에 둔다.
$credentialsFile = Join-Path $stateDirectory 'admin-credentials'
# 화면(서버 › 연결 관리)에서 더한 서버 연결 목록 — 비밀 값은 세션 비밀로 암호화된다.
$serversFile = Join-Path $stateDirectory 'admin-servers.json'
if (-not (Test-Path -LiteralPath $adminEnvironment -PathType Leaf)) {
    if ([string]::IsNullOrWhiteSpace($adminBearer)) {
        throw "server.env has no GEOSERVER_RS_ADMIN_BEARER_TOKEN; add one or remove $serverEnvironment and install again."
    }
    $password = New-RandomToken 18
    $hash = ($password | & $nodeExecutable $hashScript | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $hash -notmatch '^pbkdf2-sha256\$') { throw 'Failed to hash the initial TASTEGEO admin password.' }
    [IO.File]::WriteAllText($initialPasswordFile, $password, (New-Object Text.UTF8Encoding($false)))
    Set-Acl-Or-Throw $initialPasswordFile @('*S-1-5-18:F', '*S-1-5-32-544:F') -Replace
    Write-Utf8Lines $adminEnvironment @(
        '# TASTEGEO admin web environment. Generated by the installer; keep this file private.'
        'HOSTNAME=127.0.0.1'
        "PORT=$AdminPort"
        "NEXT_PUBLIC_SITE_URL=http://127.0.0.1:$AdminPort"
        "TASTEGEO_BASE_URL=http://$ServerListen"
        'TASTEGEO_AUTH_MODE=bearer'
        "TASTEGEO_BEARER_TOKEN=$adminBearer"
        'TASTEGEO_REQUEST_TIMEOUT_MS=60000'
        'TASTEGEO_ADMIN_USERNAME=admin'
        "TASTEGEO_ADMIN_PASSWORD_HASH='$hash'"
        "TASTEGEO_ADMIN_SESSION_SECRET=$(New-RandomToken 48)"
        'TASTEGEO_ADMIN_DISPLAY_NAME=TASTEGEO 운영자'
        'TASTEGEO_TRUST_PROXY=false'
        "TASTEGEO_ADMIN_CREDENTIALS_FILE=$credentialsFile"
        "TASTEGEO_ADMIN_SERVERS_FILE=$serversFile"
        'TASTEGEO_SERVER_NAME=이 PC 의 TASTEGEO'
    )
}
elseif ($null -eq (Read-EnvironmentValue $adminEnvironment 'TASTEGEO_ADMIN_CREDENTIALS_FILE')) {
    # 이 기능 전에 설치한 PC — 화면에서 비밀번호를 바꿀 수 있게 자리만 더한다(다른 값은 그대로).
    [IO.File]::AppendAllText($adminEnvironment, "TASTEGEO_ADMIN_CREDENTIALS_FILE=$credentialsFile`r`n", (New-Object Text.UTF8Encoding($false)))
}
if ($null -eq (Read-EnvironmentValue $adminEnvironment 'TASTEGEO_ADMIN_SERVERS_FILE')) {
    # 다중 서버 연결 전에 설치한 PC — 연결 목록 파일 자리만 더한다.
    [IO.File]::AppendAllText($adminEnvironment, "TASTEGEO_ADMIN_SERVERS_FILE=$serversFile`r`n", (New-Object Text.UTF8Encoding($false)))
}
if ($null -eq (Read-EnvironmentValue $adminEnvironment 'TASTEGEO_SERVICE_CONTROL')) {
    # 대시보드의 서버 시작 · 종료 — 관리자 웹이 이 PC 의 서버 서비스를 sc.exe 로 다룬다(apps/admin/lib/system/service.ts).
    [IO.File]::AppendAllText($adminEnvironment, "TASTEGEO_SERVICE_CONTROL=windows`r`nTASTEGEO_SERVICE_NAME=$serverServiceName`r`n", (New-Object Text.UTF8Encoding($false)))
}
else {
    # 예전 설치는 판이 붙은 서버 서비스 이름(tastegeo_server_<판>)을 적어 두었다. 처음 설치 때만 적어서, 판을 올리면 관리자 웹이
    # 이미 지운 옛 서비스를 다루려 했다. 지금 이름으로 고친다.
    $adminLines = [IO.File]::ReadAllLines($adminEnvironment)
    $fixedLines = @($adminLines | ForEach-Object { if ($_ -match '^\s*TASTEGEO_SERVICE_NAME\s*=') { "TASTEGEO_SERVICE_NAME=$serverServiceName" } else { $_ } })
    if (($fixedLines -join "`n") -cne ($adminLines -join "`n")) {
        [IO.File]::WriteAllLines($adminEnvironment, [string[]]$fixedLines, (New-Object Text.UTF8Encoding($false)))
    }
}

$serverSpecPath = Join-Path $serviceRoot 'server.json'
$adminSpecPath = Join-Path $serviceRoot 'admin.json'
$serverSpec = [ordered]@{
    serviceName = $serverServiceName
    program = $serverExecutable
    arguments = @()
    workingDirectory = $dataPath
    environmentFile = $serverEnvironment
    stdoutLog = (Join-Path $logRoot 'server.stdout.log')
    stderrLog = (Join-Path $logRoot 'server.stderr.log')
}
$adminSpec = [ordered]@{
    serviceName = $adminServiceName
    program = $nodeExecutable
    arguments = @($adminServer)
    workingDirectory = $adminRoot
    environmentFile = $adminEnvironment
    stdoutLog = (Join-Path $logRoot 'admin.stdout.log')
    stderrLog = (Join-Path $logRoot 'admin.stderr.log')
}
[IO.File]::WriteAllText($serverSpecPath, ($serverSpec | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding($false)))
[IO.File]::WriteAllText($adminSpecPath, ($adminSpec | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding($false)))

foreach ($path in @($serverSpecPath, $adminSpecPath, $serverEnvironment, $adminEnvironment, $nativeConfig)) {
    Set-Acl-Or-Throw $path @('*S-1-5-18:F', '*S-1-5-32-544:F', '*S-1-5-19:R') -Replace
}
& icacls.exe $installPath /grant '*S-1-5-19:(OI)(CI)RX' /T /C | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Failed to grant LocalService read access to TASTEGEO.' }

# 예전 이름(판이 붙은) 서비스를 먼저 멈추고 지운다 — 같은 포트를 쓰므로 새 서비스와 함께 돌 수 없다.
Remove-LegacyServices
$definitions = @(
    @{
        Name = $serverServiceName
        DisplayName = $serverServiceName
        Description = 'TASTEGEO OGC spatial server (WMS · WFS · WMTS · WCS · REST). Installed by the TASTEGEO product package.'
        BinaryPath = ('"{0}" __windows-service "{1}"' -f $hostExecutable, $serverSpecPath)
    },
    @{
        Name = $adminServiceName
        DisplayName = $adminServiceName
        Description = "TASTEGEO admin web console on http://127.0.0.1:$AdminPort. Installed by the TASTEGEO product package."
        BinaryPath = ('"{0}" __windows-service "{1}"' -f $hostExecutable, $adminSpecPath)
    }
)
foreach ($definition in $definitions) {
    $service = Get-Service -Name $definition.Name -ErrorAction SilentlyContinue
    if ($null -eq $service) {
        New-Service -Name $definition.Name -BinaryPathName $definition.BinaryPath -DisplayName $definition.DisplayName `
            -Description $definition.Description -StartupType Automatic | Out-Null
    }
    else {
        Set-ServiceConfiguration -Name $definition.Name -BinaryPath $definition.BinaryPath -StartMode 'Automatic' -DisplayName $definition.DisplayName
        Invoke-Sc @('description', $definition.Name, $definition.Description)
    }
    Set-LocalServiceAccount $definition.Name
    Invoke-Sc @('failure', $definition.Name, 'reset=', '86400', 'actions=', 'restart/60000/restart/60000/restart/60000')
    Invoke-Sc @('failureflag', $definition.Name, '1')
}

# 관리자 웹(LocalService)에게 서버 서비스의 시작 · 중지 · 상태 보기만 허락한다(RP 시작 · WP 중지 · LC/LO 상태 · RC 읽기).
$serverSddl = (@(& sc.exe sdshow $serverServiceName) | Where-Object { $_ -match '^D:' } | Select-Object -First 1)
if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($serverSddl)) { throw "Failed to read the security descriptor of $serverServiceName." }
$serverSddl = $serverSddl.Trim()
$localServiceAce = '(A;;RPWPLCLORC;;;LS)'
if (-not $serverSddl.Contains($localServiceAce)) {
    $at = $serverSddl.IndexOf('S:')
    $serverSddl = if ($at -lt 0) { $serverSddl + $localServiceAce } else { $serverSddl.Substring(0, $at) + $localServiceAce + $serverSddl.Substring($at) }
    Invoke-Sc @('sdset', $serverServiceName, $serverSddl)
}

# 켜기 — 서버가 못 뜨더라도(설정 · 데이터 문제) 설치는 끝내고, 관리자 웹에서 서버 상태를 본다.
foreach ($name in @($serverServiceName, $adminServiceName)) {
    if ((Get-Service -Name $name).Status -ne [System.ServiceProcess.ServiceControllerStatus]::Running) {
        try { Start-Service -Name $name }
        catch { Write-Warning "$name did not start: $($_.Exception.Message). See $logRoot." }
    }
}

Write-Output "TASTEGEO Admin: http://127.0.0.1:$AdminPort  (user admin, first password: $initialPasswordFile)"
Write-Output "TASTEGEO Server: http://$ServerListen/ows  (settings: $configurationRoot)"
