> 2026-11-05 최신 재개 지점: 고정 GeoServer가 허용하는 WFS1.1 UseExisting 빈 문자열 복합키를 Native가 거부함을 실제 응답으로 확정했다. 해당 분기와 실제DB 회귀를 수정했고 `empty-key-pipeline.py`(runner28597)에서 영향 범위를 검증 중이다. 직전 단계 통합 검사는 입력 무효화로 소유 프로세스만 중단·근거/캐시 보존했다. 실행 중 Native205c31cf는 이 마지막 수정 전이다. 검증 후 새 Native만 캡처/교체하고 무효화된 단계 게이트부터 재개한다. Admin116gQLJfD4cUtxOR1GEHT의 서버 기록 복원 업무 근거는 유지한다.

> 2026-11-05 최신 제품 구현: 브라우저 초안 없이 본인 서버 기록에서 미확정 피처 편집을 원래 키·기준으로 복원하는 Admin API/UI를 구현했다. 실제 새 브라우저 복원·명시 재시도·복원 후 동시 수정 충돌·권한/대상/세대 차단을 확인했다. Native205c31cf/Admin116gQLJfD4cUtxOR1GEHT. 커밋 전 강제 종료·잠금 재시작/자연 만료·세 버전 쓰기/DB 롤백과 원래 데이터 해시 유지도 확인했다. 정본: `resources/verification/postgis-composite-fids-20261102/SERVER-RESTORE-20261105.ko.md`. 전체 B 판정 전 단계 통합 Debug/Release 검사 진행 중이다. 아래 기록은 각 당시 범위다.

# 2026-11-05 최신 재개 결과

`RESULT-20261105.ko.md`와 `literal-final-data-20261105.json`이 최신 판정이다. Native205c31cf의 문자78조건과 실제 두 브라우저 저장·결과 조회·동시 수정/삭제 충돌·정상 재시작 후 재시도는 통과했다. 이전 d3 후보의 ResourceId 오류는 새 실행 파일에서 해소했다. 전체 기능은 진행 중이며 다음은 미확보 저장 중단/잠금 복구 근거다.

아래는 보존된 이전 진행 기록이다.

# 문자 FID 및 기본키 노출 — 현재 근거

상태: **진행 중**. B-POSTGIS-COMPOSITE-FIDS 및 전체 제품 완료가 아니다.

## WFS 2.0 일반 조회 분기 결함 — 추가 수정 중

Native `d3bca776`에서 레거시 두 버전52조건은 통과했고, WFS2의 일반 ResourceId JSON 조회가 전역 이력 조회로 잘못 분기해400이 되는 실제 결함을 확보했다(`literal-d3bca776.json`). 일반 JSON은 현재 저장소를 읽고, 알려진 GML 이력과 명시적 버전 탐색은 보존하도록 Server 분기를 수정했다. 새 최소 권한 PostGIS HTTP 통합 검사는 실제 DB의 현재 값과 별도 임시 이력 문서를 사용한다. 이 검사의 표식 확인을 위해 기존 transport 크레이트를 테스트 의존성으로만 연결했다. `resource-id-pipeline.json`의 첫 미완료 단계부터 재개하며, 실행 중 d3bca776에는 이 추가 수정이 아직 없다.

## 실제 브라우저

- Native `2fc50207`, Admin `O403EbUHIGdavt09U3urW`에서 독립된 관리자·편집자 브라우저로 같은 기본키 노출 설정을 열었다. 관리자 저장200, 오래된 편집자 저장412와 체크된 초안 보존을 확인했다.
- 현재 데이터 비교 → 명시적 기준 갱신 → 저장200을 확인했다. 테스트 저장소의 최종 노출 값은 원래 false다.
- 조회 전용 계정의 수정/삭제 버튼 활성화 결함을 제품에서 수정했다. 수정/삭제 비활성·등록 진입 숨김·API403을 확인했다.
- 실제 충돌 초안을 보존한 뒤 조회 전용 계정으로 전환해 미노출을 확인했다. 본인 재로그인에서 체크된 초안 복원, 이전 기준 저장412, 비교/기준 갱신 후 저장200을 확인했다. 자연 만료 시험으로 표현하지 않는다.
- 정본은 `browser-visibility-current.json`, `browser-visibility-viewer-fixed.json`, `browser-visibility-relogin-recovery.json`이다.

## 실제 제품 변경

- 문자 FID의 UTF-8 512바이트 제한과 경로형 값·제어문자·역슬래시·percent/plus 모호성 거부를 Rust와 Admin에 연결했다. 쉼표·공백·Unicode·URI 기호는 리터럴 값으로 바인딩한다.
- 레거시 XML FeatureId의 URI 표현을 한 번만 해석한다. WFS 피처 잠금의 ID 검증을 확장하되 잠금 토큰·계정·타입 이름의 기존 제한은 유지한다.
- 충돌 확인은 개별 XML ResourceId를 사용하고, 차단 초안 비교는 idsJson으로 전달하여 쉼표 키를 ID 목록으로 쪼개지 않는다. 기존 CSV ids는 기존 통합용 목록 규칙으로 유지한다.
- 문자열 기본키 생성은 고정 원본의 Java UID형 fid-접두사/underscore 형식으로 맞추고 UUID 열·DB 기본값·sequence 계약은 유지한다. 생성 nonce의 일치는 주장하지 않는다.
- 저장 응답의 XML 엔터티를 한 번만 복원하여 후속 조회·복구에서 같은 ID를 사용한다. 잘못된 엔터티와 URI 별칭은 성공 ID로 수락하지 않는다.

## 검증 범위와 진행 지점

고정 GeoServer 3.x의 문자 키13종 × WFS3버전 × KVP Filter/XML 두 전달 방식78조건을 확인했다(`literal-reference.json`). 원본3표의 해시는 보존했다. 직전 Native2fc50207에서 첫 문자 조회의 필터 구문 실패를 확보했다(`literal-2fc50207.json`). 새 Native의 동등성과 쓰기·복구는 아직 이 결과로 합격 처리하지 않는다.

공통 변경의 전체 Debug는 두 기존 보안 기대값에서 실패했고 원시 로그를 보존했다. 경로 거부를 복원하고 매개변수 바인딩된 리터럴 SQL 문자열의 새 계약을 명시했다. 관련 API/Filter/PostGIS/WFS Debug215와 엄격 workspace Clippy가 통과했다. 린트용 문서·must_use와 생성 분기 추출 이후의 PostGIS Debug도 통과했다. 과거 전체 Debug를 현재 전체 합격으로 바꾸지 않는다.

현재 Admin `WBH2PO6bxIAN6db3NtsDs`는 최종 FID/응답 복원 소스로 테스트·린트·격리 개발 빌드가 통과했고 같은 계정·세션·초안·키로 실행 중이다. 기존 기본키 노출 브라우저 증거의 역할/설정 코드는 그대로다. 최종 후보의 문자 피처 업무는 별도 확인 중이다.

이어갈 곳: `literal-pipeline.json`의 첫 미완료 게이트 → 검증 산출물 capture → 소유 Native만 동일 포트/데이터로 재시작 → 문자78조건 비교 → 현재 Admin의 문자 키 충돌/처리 결과/응답 유실·재시작 복구. 패키지·설치·운영 배포·버전·태그 변경은 하지 않았다.
