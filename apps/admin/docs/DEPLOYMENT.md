# TasteGeo Admin deployment

TasteGeo Admin은 Node.js >=24.22.2 <25 기반의 Next.js standalone 애플리케이션으로 배포한다.
운영 환경에서는 TasteGeo-Rust에 접근 가능한 내부 네트워크에 배치한다.

## 운영 환경변수

`.env.example`을 기준으로 `.env.production`을 구성한다. 관리자 비밀번호 원문 대신
`npm run password:hash`가 출력한 PBKDF2-SHA256 해시를
`TASTEGEO_ADMIN_PASSWORD_HASH`에 저장한다. 세션 비밀값은 최소 32자의 무작위 값으로
설정한다.

필수 운영 값:

- `TASTEGEO_BASE_URL`
- `TASTEGEO_AUTH_MODE`와 해당 upstream credential
- `TASTEGEO_ADMIN_USERNAME`
- `TASTEGEO_ADMIN_PASSWORD_HASH`
- `TASTEGEO_ADMIN_SESSION_SECRET`

TLS 종료 reverse proxy 뒤에 배포하고 실제 client IP 기반 로그인 제한이 필요하면,
신뢰된 proxy가 `X-Forwarded-For`를 덮어쓰도록 구성한 뒤
`TASTEGEO_TRUST_PROXY=true`를 설정한다.

## Native Node.js

```powershell
npm ci
npm run build
npm run start:standalone
```

빌드는 `.next/standalone`에 실행 코드, `public`, `.next/static`을 함께 준비한다.
상태 확인 endpoint는 `GET /api/health`다.

## Windows Service

1. Node.js >=24.22.2 <25를 설치하고 `node.exe`가 시스템 `PATH`에서 검색되게 한다.
2. `npm ci`와 `npm run build`를 실행한다.
3. 공식 WinSW x64 실행 파일을 `deploy/windows/TasteGeoAdmin.exe`로 둔다.
4. 관리자 PowerShell에서 `deploy/windows/install-service.ps1`을 실행한다.

서비스는 `127.0.0.1:3000`에서 시작되며 자동 시작과 실패 재시작을 사용한다.
외부 접근은 IIS, nginx 또는 사내 reverse proxy에서 TLS를 종료한 뒤 전달한다.

제거:

```powershell
.\deploy\windows\uninstall-service.ps1
```

## Docker / Linux

컨테이너에서 호스트의 TasteGeo-Rust에 접근한다면 `.env.production`의
`TASTEGEO_BASE_URL`을 `http://host.docker.internal:8081`처럼 설정한다.
Linux Docker에서도 compose의 `host-gateway` mapping을 사용한다.

```bash
docker compose build
docker compose up -d
docker compose ps
```

컨테이너는 non-root 사용자로 실행하며 `/api/health`로 상태를 확인한다.
