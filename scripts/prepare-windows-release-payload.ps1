[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$PayloadDirectory
)

# 공용 출시 도구(release.desktop.json windows.prepareScript)가 Windows 빌드 앞에서 부른다. 깨끗한 출시 사본(.release-gate-geo)에서
# 돌고, 도구가 이미 apps/admin 의 의존성을 설치해 둔다(package-lock.json 이 있는 폴더). 이 스크립트는
#   1) 관리자 웹을 검사(lint · typecheck · test)하고 Next standalone 으로 지어
#   2) 실행 파일 말고 설치본에 들어갈 것을 -PayloadDirectory 에 모은다 — 도구가 이 폴더 내용을
#      tastegeo-server.exe · tastegeo-service.exe 옆(설치 폴더 뿌리)에 그대로 합친다.
# 설치본 꼴(TASTEMAIL 과 같다):
#   admin\server.js · admin\.next\static · admin\public   관리자 웹(Next standalone)
#   register-packaged-services.ps1                       서비스 등록 · 해제(MSI · NSIS 가 부름, ZIP 은 직접)
#   hash-admin-password.mjs                              첫 관리자 비밀번호 해시(등록 스크립트가 씀)
#   native-config.example.json · README-WINDOWS.txt
#   release-version.txt · service-name.txt · admin-service-name.txt

$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Release version must be a stable three-part SemVer: $Version" }
$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$payloadRoot = [IO.Path]::GetFullPath($PayloadDirectory)
if (-not (Test-Path -LiteralPath $payloadRoot -PathType Container)) { throw "Payload directory is missing: $payloadRoot" }

# 서비스 이름 규칙(tools/cross-platform-release/SERVICE-NAMING.ko.md): taste<제품>-<역할>, 판 번호를 넣지 않는다.
$serviceName = 'tastegeo-server'
$adminServiceName = 'tastegeo-admin'
$adminRoot = Join-Path $repositoryRoot 'apps\admin'
$adminVersion = [string](Get-Content -LiteralPath (Join-Path $adminRoot 'package.json') -Raw | ConvertFrom-Json).version
if ($adminVersion -cne $Version) {
    throw "apps/admin/package.json version ($adminVersion) does not match the release ($Version)."
}

. (Join-Path $PSScriptRoot 'packaged-node-windows.ps1')
$nodeHome = Resolve-GeoPackagedNode -CacheRoot (Join-Path $repositoryRoot 'artifacts/staging/node-runtime')
$nodeExecutable = Join-Path $nodeHome 'node.exe'
& $nodeExecutable (Join-Path $adminRoot 'scripts/check-node-runtime.mjs')
if ($LASTEXITCODE -ne 0) { throw 'Node.js >=24.22.2 <25 is required before preparing Admin.' }

$previousPath = $env:PATH
Push-Location $repositoryRoot
try {
    $env:PATH = "$nodeHome;$previousPath"
    foreach ($gate in @('lint', 'typecheck', 'test', 'build')) {
        Write-Host "== 관리자 웹 $gate"
        & $nodeExecutable (Join-Path $nodeHome 'node_modules/npm/bin/npm-cli.js') --prefix apps\admin run $gate
        if ($LASTEXITCODE -ne 0) { throw "관리자 웹 $gate 가 어긋났습니다" }
    }
}
finally { $env:PATH = $previousPath; Pop-Location }

$nodeStage = Join-Path $payloadRoot 'node'
New-Item -ItemType Directory -Path $nodeStage -Force | Out-Null
Copy-Item -LiteralPath $nodeExecutable -Destination (Join-Path $nodeStage 'node.exe') -Force
Copy-Item -LiteralPath (Join-Path $nodeHome 'LICENSE') -Destination (Join-Path $nodeStage 'LICENSE') -Force
[IO.File]::WriteAllText((Join-Path $nodeStage 'VERSION'), "v24.22.3`n", [Text.Encoding]::ASCII)

$standaloneRoot = Join-Path $adminRoot '.next\standalone'
$standaloneServer = Join-Path $standaloneRoot 'server.js'
if (-not (Test-Path -LiteralPath $standaloneServer -PathType Leaf)) {
    throw "관리자 웹 standalone 이 온전하지 않습니다: $standaloneServer (next.config.ts 의 output: 'standalone')"
}

# standalone 에는 static · public 이 담기지 않는다. 옆에 붙인다.
$adminStage = Join-Path $payloadRoot 'admin'
if (Test-Path -LiteralPath $adminStage) { Remove-Item -LiteralPath $adminStage -Recurse -Force }
New-Item -ItemType Directory -Path $adminStage -Force | Out-Null
Copy-Item -Path (Join-Path $standaloneRoot '*') -Destination $adminStage -Recurse -Force
New-Item -ItemType Directory -Path (Join-Path $adminStage '.next\static') -Force | Out-Null
Copy-Item -Path (Join-Path $adminRoot '.next\static\*') -Destination (Join-Path $adminStage '.next\static') -Recurse -Force
Copy-Item -LiteralPath (Join-Path $adminRoot 'public') -Destination (Join-Path $adminStage 'public') -Recurse -Force
New-Item -ItemType Directory -Path (Join-Path $adminStage 'lib/runtime'), (Join-Path $adminStage 'scripts') -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $adminRoot 'lib/runtime/node-policy.mjs') -Destination (Join-Path $adminStage 'lib/runtime/node-policy.mjs') -Force
Copy-Item -LiteralPath (Join-Path $adminRoot 'scripts/check-node-runtime.mjs') -Destination (Join-Path $adminStage 'scripts/check-node-runtime.mjs') -Force
# 빌드 장비의 비밀 값이 standalone 에 따라오지 않게(.env* 는 설치본에 넣지 않는다).
Get-ChildItem -LiteralPath $adminStage -Filter '.env*' -File -Force | Remove-Item -Force

foreach ($mapping in @(
    @{ Source = 'LICENSE.md'; Destination = 'LICENSE.md' },
    @{ Source = 'NOTICE.md'; Destination = 'NOTICE.md' },
    @{ Source = 'packaging\windows\register-packaged-services.ps1'; Destination = 'register-packaged-services.ps1' },
    @{ Source = 'packaging\windows\README-WINDOWS.txt'; Destination = 'README-WINDOWS.txt' },
    @{ Source = 'docs\operations\cluster.md'; Destination = 'cluster.md' },
    @{ Source = 'apps\admin\scripts\hash-admin-password.mjs'; Destination = 'hash-admin-password.mjs' },
    @{ Source = 'docs\native-config.example.json'; Destination = 'native-config.example.json' }
)) {
    $source = Join-Path $repositoryRoot $mapping.Source
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "Windows payload source is missing: $source" }
    Copy-Item -LiteralPath $source -Destination (Join-Path $payloadRoot $mapping.Destination) -Force
}
# 샘플 데이터(GeoServer 와 같은 topp · sf · tiger · nurc · ne) — 처음 설치 때 빈 data 폴더에만 넣는다(register-packaged-services.ps1).
$sampleSource = Join-Path $repositoryRoot 'packaging\sample-data'
if (-not (Test-Path -LiteralPath $sampleSource -PathType Container)) { throw "Windows payload source is missing: $sampleSource" }
$sampleStage = Join-Path $payloadRoot 'sample-data'
if (Test-Path -LiteralPath $sampleStage) { Remove-Item -LiteralPath $sampleStage -Recurse -Force }
Copy-Item -LiteralPath $sampleSource -Destination $sampleStage -Recurse -Force

[IO.File]::WriteAllText((Join-Path $payloadRoot 'release-version.txt'), $Version, [Text.Encoding]::ASCII)
[IO.File]::WriteAllText((Join-Path $payloadRoot 'service-name.txt'), $serviceName, [Text.Encoding]::ASCII)
[IO.File]::WriteAllText((Join-Path $payloadRoot 'admin-service-name.txt'), $adminServiceName, [Text.Encoding]::ASCII)
Write-Host "== Windows 설치본 추가 파일 준비 끝: $payloadRoot"
