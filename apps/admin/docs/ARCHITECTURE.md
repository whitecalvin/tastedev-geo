# 아키텍처

```text
Browser
  ├─ /login → /api/auth/login → encrypted HttpOnly session
  ├─ protected App Router pages
  └─ /api/tastegeo/* allowlisted Route Handlers
        └─ lib/tastegeo/client.ts
              └─ TasteGeo-Rust REST / OGC endpoints
```

## 경계

- `lib/auth/**`는 PBKDF2 비밀번호 검증, AES-256-GCM 세션과 안전한 return path를 담당합니다.
- 모든 `/admin/**` 페이지는 서버 렌더 단계에서 인증 사용자를 요구합니다.
- 모든 `/api/tastegeo/**` Route Handler도 HttpOnly 세션을 서버에서 재검증합니다.
- 로그인과 로그아웃은 same-origin `POST`만 허용하고 로그인 실패 횟수를 제한합니다.
- `client.ts`만 upstream origin과 Authorization 값을 읽습니다.
- catalog route는 `ResourceId`별 명시 경로 builder를 사용하며 임의 URL을 받지 않습니다.
- WMS proxy는 허용된 KVP key만 전달합니다.
- mutation body는 리소스 wrapper 또는 SLD 문서로 제한하고 Zod로 검증합니다.

## 데이터

MVP는 별도 DB를 사용하지 않습니다. 카탈로그의 정본은 TasteGeo-Rust이며 장치별 theme 외에는 브라우저에 운영 데이터를 저장하지 않습니다.

## 실행

- 개발: `next dev`
- 일반 Node.js 실행: `next start`
- 배포: `output: 'standalone'`의 `.next/standalone/server.js`
- 대상: WinSW Windows Service 또는 non-root Docker/Linux 컨테이너

## 실패 처리

upstream timeout, network failure, 인증 실패와 HTTP 오류는 `{status, code, message, details, requestId}` 형식으로 정규화합니다. 대시보드는 upstream offline에서도 자체 화면을 렌더링합니다.
