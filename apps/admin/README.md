# TASTEGEO Admin

TASTEGEO(TasteGeo-Rust)를 운영하기 위한 웹 기반 관리자 콘솔입니다. TASTEMAIL 의 `apps/webmail` 처럼
TASTEGEO 저장소의 `apps/admin` 에 있고, 2026-10-02 옛 저장소(`GXSOFT/TASTEGEO/sources/v1.0/tastegeo-admin`)에서 옮겨 왔습니다.

화면 꼴은 tastedev-admin 과 같습니다 — 어두운 IDE 셸(맨 위 줄 · 레일 · 화면 나무 · 무대 · 상태 줄), 밝은 쪽은 레일 맨 아래 단추.
빛깔과 틀은 `app/shell.css` · `app/globals.css`(tastedev-admin 과 같은 이름 · 값), 화면 부품은 `components/ui/`,
메뉴는 `lib/navigation.ts` 입니다. 상표(마크 · 워드마크 · 아이콘 · 공유 카드)는
`resources/branding/tastedev-geo-soft-type-20261002/make-geo-brand.py` 로 만들고 `public/brand` · `public/icons` · `app/` 에 복사합니다.

Next.js 16 App Router의
Node.js 런타임, React 19, TypeScript strict mode, Tailwind CSS 4, OpenLayers와
Zod를 사용합니다. 애플리케이션 DB와 Prisma는 사용하지 않습니다.

## 구조

```text
app/                  App Router 페이지와 제한된 Route Handler
components/           관리자 화면과 공통 UI
lib/auth/              관리자 비밀번호 검증과 암호화된 HttpOnly 세션
lib/tastegeo/          서버 전용 API client, 계약, schema, capability
public/                브랜드·아이콘·Pretendard 글꼴·테마 초기화 스크립트
scripts/               로컬 스택, standalone 준비, opt-in 실서버 검증
tests/                 단위 테스트
docs/                  화면/API/아키텍처/보안 문서
```

브라우저는 TasteGeo-Rust에 직접 접속하지 않습니다. 모든 요청은 `/api/tastegeo/**`의 명시적 allowlist를 거치며, upstream URL과 Basic/Bearer 인증정보는 서버 환경에서만 사용합니다.

## 시작

1. `.env.example`을 참고해 `.env.local`을 준비합니다.
2. `npm run password:hash -- --env`로 관리자 비밀번호 해시 줄을 만들어 `.env.local`에 붙입니다. 해시의 `$`는 `\$`로 적혀 나옵니다 —
   Next.js가 `.env` 파일의 `$이름`을 다른 변수로 바꿔 치우므로(따옴표로 감싸도) 그대로 적으면 로그인이 되지 않습니다.
3. 의존성을 설치하고 개발 서버를 실행합니다.

```bash
npm install
npm run dev
```

기본 주소는 `http://localhost:3000`입니다. `/login`에서 환경변수로 구성한 관리자
계정으로 로그인하며, 서버는 암호화된 HttpOnly 세션 쿠키를 발급합니다.

## 환경변수

- `TASTEGEO_BASE_URL`: 고정 TasteGeo-Rust origin
- `TASTEGEO_AUTH_MODE`: `basic`, `bearer`, `none`
- `TASTEGEO_USERNAME`, `TASTEGEO_PASSWORD`: Basic 인증
- `TASTEGEO_BEARER_TOKEN`: Bearer 인증
- `TASTEGEO_REQUEST_TIMEOUT_MS`: upstream timeout, 500~120000ms
- `NEXT_PUBLIC_SITE_URL`: metadata에 사용할 신뢰된 사이트 origin
- `TASTEGEO_ADMIN_USERNAME`: 관리자 아이디
- `TASTEGEO_ADMIN_PASSWORD_HASH`: `npm run password:hash`로 생성한 비밀번호 해시
- `TASTEGEO_ADMIN_SESSION_SECRET`: 세션 암호화용 32자 이상 무작위 값
- `TASTEGEO_ADMIN_DISPLAY_NAME`: 화면에 표시할 운영자 이름
- `TASTEGEO_ADMIN_SESSION_TTL_SECONDS`: 세션 수명(기본 28,800초)
- `TASTEGEO_TRUST_PROXY`: 신뢰된 reverse proxy의 client IP header 사용 여부
- `TASTEGEO_ADMIN_CREDENTIALS_FILE`: 화면(시스템 › 관리자 계정)에서 바꾼 비밀번호 해시를 둘 파일(절대 경로, 서비스 계정이 쓸 수 있는 곳). 있으면 `TASTEGEO_ADMIN_PASSWORD_HASH` 보다 먼저 쓰고, 비밀번호를 바꾸면 다른 브라우저의 세션은 끝난다. 비우면 바꾸기 기능이 꺼진다.

실제 credential은 브라우저 코드, API 응답, audit 메시지에 포함하지 않습니다.
카탈로그를 재구성하는 mutation이 10초를 넘기는 데이터 디렉터리에서는
`TASTEGEO_REQUEST_TIMEOUT_MS=60000`처럼 운영 규모에 맞게 늘립니다.

현재 로컬 TasteGeo-Rust 소스와 컴파일된 서버를 함께 확인하려면 Windows에서
`scripts/run-local-verification-stack.ps1`을 실행할 수 있습니다. 이 스크립트는
검증 세션 동안만 임시 Rust Bearer credential을 프로세스 환경에 만들고, 종료 시
Rust 서버도 함께 종료합니다. 로컬 관리자 계정은 `.runtime`에 생성되며 Git에서
제외됩니다.

터미널을 닫아도 유지되는 로컬 백그라운드 실행은 다음 스크립트를 사용합니다.

```powershell
.\scripts\start-local-stack.ps1
.\scripts\stop-local-stack.ps1
```

standalone 빌드의 로컬 실행은 빌드 후 다음처럼 확인합니다.

```powershell
npm.cmd run build
.\scripts\start-local-stack.ps1 -Production
```

## 검증

```bash
npm run lint
npm run typecheck
npm run test
npm run build
npm run verify
```

## Windows 서비스 배포

Production 빌드는 `.next/standalone/server.js`와 필요한 최소 Node 모듈을 함께
생성합니다. Node.js 22.13 이상에서 다음처럼 독립 실행할 수 있습니다.

```powershell
$env:PORT = '3000'
$env:HOSTNAME = '127.0.0.1'
npm.cmd run start:standalone
```

제품 설치에서는 Rust Server와 Admin을 각각
`tastegeo_server_<version>`, `tastegeo_admin_<version>` 서비스로 등록합니다.
Admin 서비스는 Server 서비스에 의존하며, 설치·제거 계약과 운영 절차는
`tastegeo-server/docs/operations/windows-product-services.md`에 정의되어 있습니다.
`tastegeo-web`은 제품 소개·다운로드 사이트이므로 이 두 native 서비스에 포함하지
않습니다.

컨테이너와 서비스 모니터링은 `GET /api/health` 또는 `GET /api/health/live`로
Admin 프로세스를 확인하고,
`GET /api/health/ready`로 Admin에서 Rust Server까지의 실제 준비 상태를 확인합니다.
두 endpoint는 인증정보나 upstream 오류 본문을 반환하지 않으며 캐시되지 않습니다.

실제 TasteGeo-Rust가 준비된 환경에서만 다음 opt-in 검증을 실행합니다.

```bash
npm run verify:integration
```

## 구현 범위

- 인증된 관리자 레이아웃과 로그아웃
- live/ready/version/status/system-status/metrics 대시보드
- Workspace, Namespace, DataStore, FeatureType, Layer, Style, LayerGroup, CoverageStore, Coverage 관리
- SLD 업로드·편집·기본 검증
- OpenLayers WMS 미리보기와 GetFeatureInfo
- WMS/WFS/WMTS/WCS 설정 및 Capabilities
- 전역 설정, 로깅, 보안 역할/ACL 조회
- 확인 문구를 요구하는 Reload/Reset

백업, 결제, SaaS 플랜, 테넌트, 초대, 범용 외부 URL proxy와 서버가 제공하지 않는 기능은 포함하지 않습니다.
