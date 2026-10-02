# 보안

## Credential

- Basic/Bearer 값은 서버 전용 환경변수에서만 읽습니다.
- Client Component props, API JSON, 화면, URL과 로그로 전달하지 않습니다.
- upstream error body에 credential 관련 표현이 있으면 일반 오류로 교체합니다.
- `.env.example`에는 변수명과 비어 있는 placeholder만 둡니다.

## SSRF와 경로

- `TASTEGEO_BASE_URL`은 고정 환경값이며 사용자가 변경할 수 없습니다.
- API에는 범용 proxy가 없습니다.
- catalog path segment는 길이와 문자를 검증하고 `encodeURIComponent`로 인코딩합니다.
- WMS query는 고정 allowlist만 전달합니다.
- redirect는 따라가지 않습니다.

## 인증·인가

- `/admin/**`는 자체 관리자 세션을 요구합니다.
- 관리자 비밀번호는 PBKDF2-SHA256 해시로만 구성하며 원문을 환경변수에 저장하지 않습니다.
- 세션 payload는 AES-256-GCM으로 암호화·인증하고 HttpOnly, SameSite=Strict 쿠키로 전달합니다.
- 운영(`NODE_ENV=production`) 세션 쿠키는 Secure 속성을 사용하므로 TLS reverse proxy가 필요합니다.
- 로그인·로그아웃은 same-origin POST로 제한하고 로그인 실패 횟수를 제한합니다.
- API Route Handler는 UI와 별개로 인증을 재검증합니다.
- 자체 계정은 단일 운영자 인증이며 조직별 인가를 대신하지 않습니다. 다중 사용자·중앙 계정 정책이 필요하면 사내 OIDC/SSO로 교체합니다.
- 최종 리소스 권한은 TasteGeo-Rust의 default-deny 정책이 재검증합니다.

## Mutation

- 서버가 실제 제공하는 method/path만 허용합니다.
- delete, reload, reset은 별도 dialog와 정확한 확인 문구를 요구합니다.
- reload/reset 중복 실행 버튼을 비활성화합니다.
- SLD는 크기와 루트 요소를 UI에서 검사하며 서버 parser가 최종 검증합니다.

## 운영 배포

- `TASTEGEO_BASE_URL`의 네트워크 접근을 관리자 사이트 런타임으로 제한합니다.
- HTTPS와 사내 private access policy 또는 네트워크 allowlist를 사용합니다.
- 실제 credential은 호스팅 secret store에서 관리합니다.
