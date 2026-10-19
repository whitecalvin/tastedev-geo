# 공개 도메인 로그인 redirect 수정

DEV_VERIFIED_AUTH_PUBLIC_ORIGIN · baseline23e63c0/0.2.13 + 미커밋 입력. 사용자 증상: geo.tastedev.net 로그인 완료 뒤 localhost:6740 이동.

원인: 로그인 성공/실패·로그아웃·SSO 콜백 내부 이동이 request.url을 기준으로 절대 URL을 만들었다. Next 프록시 내부 URL이 localhost이면 Location에 그 주소가 노출됐다. CSRF는 이미 명시적 TASTEGEO_TRUST_PROXY 설정을 따랐지만 redirect 구성은 달랐다.

공통 localAuthRedirect로303/상대 Location/no-store를 반환한다. 실제 브라우저의 공개 origin을 유지하며 전달 헤더를 새로 신뢰하지 않는다. 외부/protocol-relative/backslash 외부 URL은 거부한다. safeReturnPath·세션 cookie·로그인 실패 제한·CSRF·IdP authorization/token endpoint 및 설정 redirect_uri 계약은 유지한다. SSO의 IdP 이동 자체는 기존 절대 주소를 유지한다.

검증: Admin 고유270 PASS(root268+server2), 전체ESLint·production Next build/TypeScript PASS. JS unit에는 별도 Debug/Release 설정이 없다. 원래 root266 중262 성공/실행제한4실패는 해당 파일5 재개로 성공했고 중복1을 합산하지 않는다. 새 helper2와 기존 server2를 추가한다. 첫 직접 route unit 시도는 react-server 조건과 Next navigation/React context가 호환되지 않아 모듈 로딩 실패했다. 입력/로그를 보존하고 helper unit 및 실제 production HTTP route 검증으로 대체했다.

전용 루프백3312·가짜 계정으로 실제 최종 standalone의 공개HTTPS origin/내부Host localhost:6740 요청을 보냈다. 로그인 성공303 상대경로·Secure/HttpOnly/Strict cookie, 실패/외부returnTo거부, CSRF403, logout303+만료, SSO미설정 start/callback303, 직접로컬 로그인303 총7 흐름 PASS. 실제 IdP·배포된 공개 사이트의 사용자 로그인을 검증한 것은 아니다. 런타임은 product/DB/IdP ambient env를 제거하고 전용 state/audit 경로를 사용했으며 소유 자식을 종료했다.

Admin BUILD_ID: 7O16mOmjRltStTJQUfci8 · entry SHA: 248c609f200deb29492ee1dbdc93b25eefb75c71541d0850f6908956abca0165. Next가 추가한 생성 tsconfig include만 원래 바이트로 복원했고 compilerOptions는 동일하다. 기존 변경·운영 서비스·DB·인증 설정·버전/설치 패키지를 변경하지 않았다. Rust·PostGIS는 무영향으로 재빌드/재검증하지 않았다. 운영 서비스에 수정본을 반영하지 않았으며 설치 패키지 작업은 사용자 담당이다. 설치본/공개도메인 실제 로그인은 반영 이후 별도 확인한다. OIDC 사용 시 공개 redirect_uri 등록/설정은 별도로 유지해야 한다.
