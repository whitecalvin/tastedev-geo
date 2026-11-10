# 확인된 미구현 3항목 — 구현·개발 검증 종료

2026-11-11. 사용자 지정 기존 세 항목의 원래 완료 조건을 대상으로 구현했다. 새 기능 ID나 다음 작업을 추가하지 않으며 이 작업은 종료한다. 패키지·설치·운영 배포·버전·태그·커밋·푸시는 수행하지 않았다. 기존 소스 변경·운영 데이터·검증 기록·복구 키를 보존했다.

| 기존 항목 | 제품 변경 | 확인 근거 |
|---|---|---|
| D-MULTI-BACKEND-EDIT-RECOVERY | v2 키를 명시적 백엔드에 고정하고 원래 UUID 키를 보존한다. 카탈로그 스냅샷·권한·DB별 세대/유지보수/명세를 검사한다. Admin 저장·조회·복구가 같은 대상을 사용한다. | 실제 격리 PostGIS 두 DB의 응답 유실, 동일 키 재시도, 다른 계정·조회 전용·익명 거부, 프로세스/DB 중단·재시작, 실제 pg_dump/pg_restore 일관·불일치 복원, 동시 재개, Chrome/Edge 저장·충돌·결과 조회·차단 초안 보존 |
| B-RASTER-WINDOW-IO-PROFILES | 전체 선택 이미지를 먼저 풀던 디코더를 원본 창과 겹치는 타일·스트립·overview의 디코딩으로 바꿨다. 형식별 값과 기존 보간을 유지하며 취소와 mosaic 누적 한도를 검사한다. | 실제 4096×4096 TIFF의 작은 창은 tile 1028 한 개·메타데이터 뒤 최대512바이트, strip 원본은 8/9만·메타데이터 뒤8192바이트 미만을 읽는다. 값·범위·overview·취소·동시 mosaic 한도 회귀 통과 |
| E-COG-SETTINGS-AUTH-PROFILES | cog:// URL 변환, HTTP reader 설정, 원본 origin에 고정한 Basic/Bearer 및 서명 URL의 환경변수 비밀 참조, REST JSON/XML과 Admin 입력/초안을 연결했다. | 고정 GeoServer 실제 COG Java 클래스 20검사, 해시로 고정한297개 라이브러리, 실제 loopback 인증·범위 응답 및 REST 보안 테스트, Chrome/Edge 공개 URL/참조 이름 복원·서명 비밀값 초안 배제 |

## 검증과 후보 식별

- 고정 기준: GeoServer 3.1.0-SNAPSHOT, commit 43aad8a81dec0d5376ad58f7929b3cac60a7dbbb. 실제 COG 클래스와 라이브러리 결합은 reference-cog/source-binding.json 및 result.json에 있다. 외부 클라우드 계정·전체 community 웹 런타임 검증으로 확대 해석하지 않는다.
- 현재 소스는 rust-current-inputs.json과 admin-current-inputs.json의 해시로 고정했다. Rust 전체 Debug/Release 각각1416 PASS·42 ignored(각92개 결과 블록), strict Clippy 전체 targets/features, Release Native 빌드를 통과했다. ignored 테스트는 통과로 계산하지 않았다.
- 실제 Native 장애/복원/브라우저 검증은 보존된 a4409317… 실행 파일로 수행했다. 최종 빌드7adce828…는 같은 고정 소스의 별도 빌드 산출물이다. 동일 바이너리라고 합치지 않았으며 candidate-binding.json에 두 해시를 구분했다.
- Admin 전체 테스트의 기존402성공과 소켓 권한 때문에 실패한1건의 격리 외부 재개 성공을 보존했다. URL 초안 변경의 관련11검사·type/lint·최종 production build를 추가했다. 추가로 확인한 저장 준비503 원시 JSON 안내를 초안 보존·운영자 점검 안내로 수정하고 해당 route lint/type/build와 실제 브라우저를 재확인했다. 기존 정상 저장/충돌 브라우저 결과는 이 오류 표시만의 변경 영향 밖이므로 재사용했다. 실패한 브라우저 검증은 실행 링크의 연결 버전 누락/잘못된 응답 대기 및 UTF8 영수증 읽기 문제를 고친 뒤 실패 단계부터 재개했다. 원본 로그와 영수증은 삭제하지 않았다.
- 실제 Chrome·Edge의 feature driver는 예전 Shapefile/DBF 표시명을 물려받았지만 이번 데이터는 독립 PostGIS public.points이다. 원시 영수증을 고치지 않고 candidate-binding.json과 admin-integration-result.json에 실제 fixture를 명시했다.

## 지원 경계와 종료

- 독립 DB 사이 분산 트랜잭션은 제공한다고 주장하지 않는다. 하나의 편집 요청은 명시적으로 하나의 원자적 백엔드에 속한다. 다른 대상 재시도와 이전 세대 실행은 차단한다.
- COG HTTP 범위를 구현했다. S3/GS/Azure SDK reader와 useCachingStream=true는 원래 완료 조건의 명시적 거부 선택지로 처리하며 등록·가져오기에서 거부한다. HTTPS·SSRF·호스트/원본 고정·리다이렉트 금지·범위·ETag·취소·자원 한도는 유지한다.
- TIFF의 기준은 실제 읽은 source coding-unit/바이트/출력 예산이다. 지연시간·메모리 SLO 또는 모든 형식의 동등성을 새로 주장하지 않는다.
- 운영 데이터와 사용 중인 다른 작업은 건드리지 않았다. 소유한 Native·PostgreSQL·Admin·두 headless 브라우저는 종료하고 일회성 runtime 폴더는 제거했다. 현재 유효한 Cargo/Admin/Java 캐시와 해시 고정 실행 파일·입력/출력 근거는 보존했다.
- 이 보고서의 완료는 지정된 세 항목의 구현·개발 검증 완료이다. 기존 넓은 부모 목표의 상태나 설치 인수를 변경하지 않는다. 후속 범위를 추가하지 않고 종료한다.
