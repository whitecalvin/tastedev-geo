# 현재 후보의 WFS 전역 서비스 수준 검증

## 현재 후보의 WFS 전역 서비스 수준 검증 — 2026-11-01

**SCOPED_WFS2_GLOBAL_LEVELS_CURRENT_REVALIDATED · A-WFS-GLOBAL-SERVICE-LEVELS**. 커밋77ef642/0.2.32, Native5f130f7c를 그대로 사용하고 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 새 사본에서 실행했습니다. 기존 소유 cluster 안에 새 전용 DB를 만들고, 관리자/DB/역할/스키마 생성 권한이 없는 앱 역할로 두 제품 각각96개 업무 조건을 확인했습니다. BASIC·TRANSACTIONAL·COMPLETE의 설정·세 버전 Capabilities·실제 추가/수정/삭제·두 잠금 방식·반환·토큰 없는 쓰기 거부·조회 전용/익명 쓰기 거부를 확인했습니다. 조회 전용 사용자가 실제 조회에 성공하는지도 별도로 검증했습니다.

선택 응답은68일치/28차이(권한 오류 형식24·잠금 locator4)이며 전체 응답 동등성을 뜻하지 않습니다. 실제 PostgreSQL CHECK 위반은 Native/GeoServer 각각2건의 SQL 실패를 확인했고, BASIC 사전 거부를 포함한 롤백6조건에서 선행 수정이 남지 않았습니다. 정식 .xml 입력·JSON 조회·부분 갱신/잘못된 입력 보존6조건, Native의 수준별 재시작/권한/가상경로 대체6조건 및 동시60요청도 통과했습니다. 기능 광고와 명시적 잠금 호출의 허용 수준은 기준3.x처럼 별도로 취급했습니다.

검증 준비의 오래된 사용자 REST 경로, 잠금 마이그레이션 누락, 소유권 이전 후 시퀀스 권한 누락을 수정했습니다. 실패 자료를 보존하고 잘못된 DB 권한으로 실패한 업무 게이트만 올바른 최소권한 환경에서 재개했습니다. 서비스 수준 업무의 새 회귀는 없었으며 실행 소스와25언어 변경 사항 원고를 보존했습니다. 유효한 Native Debug436/Release436(각 ignored8), PostGIS50/50, Admin380/린트/빌드는 실제 입력·로그·산출물 해시를 확인해 재사용했습니다.

REST의 추가 미해결 차이는 B-OWS-DATA-MEDIA-PROFILES에 연결했습니다. XML 본문을 .json 경로로 보내면 GeoServer200/Native415이며, 잘못된 XML enum은 GeoServer500/Native400입니다. Native의 기존 명시적 접미사/입력 형식 계약은 유지했고 정식 .xml 경로는 양쪽에서 성공했습니다. 이 두 프로파일이나 기존28차이를 해결 완료로 표시하지 않습니다. 레거시 실제 쓰기·혼합/다중 백엔드 원자성·전체 UI/복구 인수도 별도입니다.

현재 글로벌 수준 receipt만 새 후보에 연결하고 기존 공통13·PostGIS 생명주기·기본키 근거를 유지했습니다. 기존 데이터·원본·샘플·초안/복구 키·역사 정본950개·캐시를 보존했습니다. 기존 기본키 fixture 행 해시는 유지됐고 실제 변경은 새 시험 DB에만 발생했습니다. 모든 소유 프로세스와 활성 잠금/변경 permit을 정리했습니다. 다음 생성 순서는 A-WFS-LEGACY-WRITE-PROFILES입니다. 전체 A단계/제품/공식 QA 완료가 아니며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-global-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json,followup-profiles.json}.

## 검증과 재개의 구체적 경계

- 새 전용 DB의 native/reference 스키마에 독립적인 serial 시퀀스·seed·CHECK 제약을 만들었습니다. 앱 계정은 DML/시퀀스 사용만 허용하고 DDL 및 관리자 권한은 갖지 않습니다. 원래 기본키 검증 DB의 데이터 해시도 종료 전에 대조했습니다.
- 현재 잠금 backend는 자동 DDL 대신 운영자 마이그레이션을 요구합니다. 테이블 미준비 상태의 시작 실패는 보호 동작으로 보존했고, 운영자 DDL 후 최소권한으로 정상 실행했습니다. 소유권 이전이 serial 시퀀스 권한에도 영향을 주는 준비 오류는 별도 기록했습니다.
- 두 제품에서 모든 지원 수준의 명시적 LockFeature/GetFeatureWithLock이 실제 동작하지만, 광고와 실제 호출의 전제는 다릅니다. BASIC은 피처 DML을 차단하고, 잠금 반환을 위해 권한 있는 명시적 수준 변경을 사용했습니다. 단일 쓰기 backend에서만 검증했습니다.
- XML 형식의 정식 경로는 settings.xml입니다. settings.json에 XML을 보내는 교차 형식과 잘못된 XML enum의 오류 응답은 아직 동등하지 않습니다. 현재 Native 단위 테스트가 명시적으로 보장하는 접미사 우선 계약을 조용히 변경하지 않았습니다. 향후 미디어/오류 프로파일 구현에서 공개 계약과 기존 클라이언트 영향까지 함께 검토해야 합니다.
- private/original-bodies에 원시 응답을 보존했습니다. 공개 archive의 응답 사본은 WFS lockId를 치환하고 SHA 대응을 response-redaction.json에 기록했습니다. 인증 토큰·쿠키·사용자/등록부·DB 상태는 공개 archive에 포함하지 않습니다.
- 제품 소스가 변하지 않아 이미 유효한 구성 요소 검사·빌드를 다시 실행하지 않았습니다. 새로 실행한 업무96/제품, 롤백6, XML6, 재시작/대체/권한6 및 동시60을 기존 검증 수량이나 제품 완성률로 합산하지 않습니다.
