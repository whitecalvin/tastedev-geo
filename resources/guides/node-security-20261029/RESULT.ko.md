# 내장 Node.js 보안 기준 — 2026-10-29

DEV_VERIFIED_SOURCE · 제품 0.2.28 · 기준 main 051590d + 현재 변경.

## 원인과 수정

- Windows/Linux는 Node 24 메이저만 검사해 실제 개발 런타임 24.11.1을 허용했다. Docker 세 단계도 Node22.13이었다.
- 제품 공통 정책은 >=24.22.2 <25다. Admin 빌드 설정과 Node instrumentation(알림 off보다 먼저), Windows 준비/서비스 등록, Linux 빌드/번들 입력 검사가 같은 정책을 사용한다. npm engines/lockfile과 Docker24.22.2를 맞췄다. 환경변수로 검사를 해제하는 분기는 없다.
- Windows는 기존 계약대로 외부 Node를 사용한다. Linux DEB/RPM은 선택한 Node를 포함하며 구버전을 거부한다. macOS의 기존24.22.2 고정은 보존하고, 공식 SHASUMS와 불일치한 arm64 tar.gz SHA를 aa9549349e47dffaa42dcf95d6e06ade8c4bdafc980979883b88767670df385a로 교정했다. 공용 패키지 도구는 복제/수정하지 않았다.
- 원인 근거: https://nodejs.org/en/blog/vulnerability/october-2026-security-releases 및 https://nodejs.org/en/blog/release/v24.22.1 . 24.22.1의 보안 수정 이후24.22.2를 제품 최소 기준으로 채택했다. 전체 취약점 익스플로잇 검증을 주장하지 않는다.

## 검증

- 공식 https://nodejs.org/dist/v24.22.2/SHASUMS256.txt 를 받아 win-x64/node.exe SHA256 1c331340fa6cac5e4294725959070a143fa0507195a78ad77eed7943f719aac9와 일치 확인. 시스템 Node는 변경하지 않고 프로젝트 격리 실행 파일만 사용했다. GPG 서명 검증과 별도 공급망 인수는 하지 않았다.
- Admin 고유344(342+server2) PASS. 첫342 중326 PASS/16 EPERM; 실패8파일53 중49 PASS/4 샌드박스link EPERM; 최종 실패파일5 PASS. 중복 성공은 합산하지 않았다. 임시 경로를 프로젝트 내부로 옮기고 마지막 실패분만 샌드박스 밖에서 재개했다. 실패 로그를 보존했다.
- 전체 ESLint, 독립 TypeScript, production Next16.2.6 빌드 PASS. JavaScript에는 별도 Debug/Release 모드 테스트가 없어 동일 테스트를 이중 실행하지 않았다. 최초 sandbox compile 정체는 소유PID/경로를 확인해 해당 프로세스만 종료한 뒤 동일 입력/캐시에서 재개했다. 빌드가 추가한 tsconfig 경로/포맷만 내용 동등성을 확인하고 원래 바이트로 복원했다.
- 실제24.11.1 CLI와 알림 off instrumentation 시작 거부,24.22.2 허용 확인. 경계/다른메이저/prerelease 거부와 package/lock 계약2건은342에 포함한다.
- 실제24.22.2에서 DNS NUL 입력 거부, 비정규 IP3종 TLS DNS-SAN 인증 거부, 수정된 Brotli error constant 존재 확인. Brotli 악성 payload/RCE를 실행하지 않았다.
- 변경 PowerShell2/Bash2 구문 PASS. 생산 번들에 정책 문자열 포함 확인. 사용자용25언어 변경 원고 갱신.

## 보존 및 범위

운영 서버/설치본/시스템 Node/데이터/원래 키/이전 검증/공용 도구/패키지/버전/태그는 변경하지 않았다. Rust 소스 변경이 없어 Rust 재컴파일/회귀는 수행하지 않았다. 설치 패키지 생성·설치·운영 배포·Docker 이미지 빌드·Linux/macOS 실제 실행·독립 QA·커밋/푸시는 수행하지 않았다. 기존 설치본의 취약한 런타임이 교체됐다는 의미가 아니다. 사용자의 기존 공용 도구로 승인된 소스/Node 런타임을 반영한 뒤 해당 플랫폼 설치/실행을 별도로 인수해야 한다.

원본 실행 파일·전체 로그·실패 fixture·Next 캐시는 프로젝트 resources/verification/node-security-20261029 및 apps/admin/.runtime/node-security-20261029에 보존한다. 이번 자료에 이전의 성공 근거를 새 런타임 합격으로 승격하지 않는다.

정본 로그는 줄끝공백/개행을 정규화한 사본이며 원본 바이트 로그는 verification 경로에 보존했습니다.
