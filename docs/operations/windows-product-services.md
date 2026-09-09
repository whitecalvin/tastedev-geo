# TasteGeo Windows product services

TasteGeo의 Windows native 제품 배포는 다음 두 개의 버전 서비스로 구성한다.

- `tastegeo_server_<version>`: Rust OGC/REST 서버
- `tastegeo_admin_<version>`: TasteGeo Admin standalone Node.js 서버

Admin 서비스는 Server 서비스에 의존한다. 두 서비스는 기본적으로
`NT AUTHORITY\LocalService`, 자동 시작, 비정상 종료 시 5초 후 재시작으로
등록된다. 서비스 중지는 NSSM의 console stop 경계를 통해 최대 15초 동안 정상
종료를 기다린다.

## 빌드 입력

TasteGeo Admin은 `next.config.ts`의 `output: 'standalone'` 계약으로 빌드한다.

```powershell
npm.cmd run lint
npm.cmd run typecheck
npm.cmd run test
npm.cmd run build
```

서비스 런타임 진입점은 `dist\standalone\server.js`다. 개발 도구 전체가 아니라
standalone 디렉터리와 Node.js 22.13 이상만 배포한다.

## 설치 전 준비

다음을 절대경로로 준비한다.

- TasteGeo Server Windows 실행 파일
- 검증된 native server JSON 설정
- Server 전용 환경 파일
- TasteGeo Admin `dist\standalone` 디렉터리
- Admin 전용 환경 파일
- Node.js와 NSSM 실행 파일
- LocalService가 쓸 수 있는 로그 디렉터리

환경 파일은 `NAME=value` 형식만 허용한다. 실제 credential은 명령 출력이나
배포 증거에 기록하지 않는다. Server 설정의 `data_dir`, `state_path`,
`tile_cache_dir` 접근 권한은 설치 전에 운영자가 별도로 부여한다.

## 설치

먼저 `-Apply` 없이 preflight를 실행하고, 같은 입력으로 관리자 PowerShell에서
한 번만 적용한다.

```powershell
pwsh -NoProfile -File .\tools\install-windows-product-services.ps1 `
  -Version 0.1.0 `
  -ServerBinaryPath C:\TasteGeo\server\tastegeo-server.exe `
  -ServerConfigPath C:\ProgramData\TasteGeo\native-config.json `
  -ServerEnvironmentPath C:\ProgramData\TasteGeo\server.env `
  -AdminStandaloneDirectory C:\TasteGeo\admin `
  -AdminEnvironmentPath C:\ProgramData\TasteGeo\admin.env `
  -NodePath C:\TasteGeo\runtime\node.exe `
  -NssmPath C:\TasteGeo\runtime\nssm.exe
```

검증 후 마지막에 `-Apply`를 추가한다. 설치 스크립트는 Server를 먼저 등록하고
Admin에 Server dependency를 설정한다. 중간 실패 시 이번 실행에서 등록한
서비스만 역순으로 제거한다.

## 실행 확인

Server readiness가 통과한 다음 Admin을 시작한다.

```powershell
Start-Service tastegeo_server_0_1_0
Invoke-WebRequest http://127.0.0.1:8081/health/ready -UseBasicParsing
Start-Service tastegeo_admin_0_1_0
Invoke-WebRequest http://127.0.0.1:3000/api/health/live -UseBasicParsing
Invoke-WebRequest http://127.0.0.1:3000/api/health/ready -UseBasicParsing
```

Admin `live`는 WebAdmin 프로세스만 확인하고 `ready`는 Rust Server 연결까지
확인한다. 운영 qualification은 Admin의 인증 경계, Server 장애 후 두 서비스의 복구,
graceful stop, 재부팅 후 자동 시작을 별도 증거에 결합해야 한다.

## 제거

제거 도구는 두 서비스의 실제 Application이 예상 Node/Server 실행 파일과
일치할 때만 진행한다. Admin을 먼저 중지·제거한 다음 Server를 제거한다.

```powershell
pwsh -NoProfile -File .\tools\remove-windows-product-services.ps1 `
  -Version 0.1.0 `
  -ExpectedServerBinaryPath C:\TasteGeo\server\tastegeo-server.exe `
  -ExpectedNodePath C:\TasteGeo\runtime\node.exe `
  -NssmPath C:\TasteGeo\runtime\nssm.exe `
  -Apply
```
