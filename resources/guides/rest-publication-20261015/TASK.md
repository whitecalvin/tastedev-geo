# REST 레이어 발행 — 2026-10-15

- 승인: 격리 Server/Admin/PostGIS의 단계별 REST 발행, 권한/만료/동시 수정/실패 복구 구현·검증.
- 시작 기준: bf3714b / 0.2.7 / main, 기존 작업 트리 깨끗함.
- 영향: Admin 발행 도움말·계정별 영속 기록·실행 API, Server 레이어 GET ETag 및 PUT If-Match 원자적 검사.
- Server 런타임 소스 변경으로 이전 Native 산출물의 실행 검증 재사용은 무효. 변경 Server 컴포넌트 Debug/Release 테스트·Clippy·Release 빌드 필요. Admin 컴포넌트 단위/린트/운영 빌드 필요. 무관한 workspace·설치/패키징/배포는 제외.
- 기록 버전 충돌은 같은 발행 기록의 두 브라우저 실행에 적용. 레이어 If-Match는 정상 카탈로그 변경 경로의 원자적 갱신에 적용. 직접 SQL/파일 수정과 분산 외부 시스템의 원자성을 주장하지 않음.
- 완료 단계·운영 데이터·기존 리소스 자동 삭제 없음. 응답 불명확 시 이름만으로 자동 채택하지 않음. 재로그인 후 같은 계정/연결 기록 복구.
- 상태: DEV_VERIFIED_REST_PUBLICATION. Admin 244 고유 사례·Native Debug/Release 각 250 PASS/8 ignored·린트/포맷/최종 빌드/타입·실제 격리 13 시나리오 PASS. 실패/무효화된 항목만 재개했고 모든 소유 listener 종료/fixture 보존.
- 근거: RESULT.ko.md, checkpoint.json, 입력/산출물/원본 로그/무결성 manifest. 원본 runtime: ../../verification/rest-publication-20261015.
