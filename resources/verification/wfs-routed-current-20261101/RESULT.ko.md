# 현재 후보의 혼합·다중 저장소 WFS 쓰기 검증

## 현재 후보의 혼합·다중 저장소 WFS 쓰기 검증 — 2026-11-01

**SCOPED_ROUTED_WRITE_CURRENT_REVALIDATED · A-WFS-ROUTED-WRITE-PROFILES**. 커밋9f2f83a/0.2.32의 Native5f130f7c와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 사용했습니다. 새 전용 PostGIS DB 두 개·공유 백엔드 두 저장소·SELECT 전용 저장소와 원본 샘플의 사본에서 WFS1.0/1.1/2.0의 실제 대상 선택·CRUD·잠금·해제·권한·커밋·롤백198조건/제품이 통과했습니다. 여섯 스키마의 실제 앱 권한을 확인했고, reader의 정상 조회 성공을 별도로 확인했습니다.

선택 응답은117일치/81차이입니다. 권한 오류 형식72·독립 DB 쓰기 사전 거부3·기존 WFS 오류 형식6이며 완전한 응답 동등성은 아닙니다. 같은 백엔드 두 저장소의 원자성을 확인했고, Native의 독립 DB 변경 요청은 첫 쓰기 전에 거부됐습니다. GeoServer는 독립 DB 양쪽을 변경할 수 있지만 Native에 분산 커밋을 구현했다고 표시하지 않습니다. 응답 FID와 대상 DB18쌍 및 같은FID HTTP조회18건, 두 쓰기 계정의 잠금 소유권33조건도 통과했습니다. 타 계정 잠금 해제에 대한 Native의 보호는 유지했습니다.

현재 복구 안전성17조건을 확인했습니다. 유일한 쓰기 백엔드에서는 데이터/처리 결과 원자성, 동일 키 재시도·조회, 응답 유실·프로세스 재시작, 실패 후 원래 키 재사용과 타 계정 조회 차단이 유지됐습니다. 여러 독립 쓰기 백엔드의 execute/lookup/generation은 키를 나누거나 임의의 DB로 실행하지 않고 차단했습니다. 이는 기존 키 안전성 검증이며 다중 DB 복구·복원 조정 구현 완료가 아닙니다. 과거 원본 키의 역사 근거를 새 후보 실행으로 바꿔 쓰지 않았습니다.

새 제품 실행 소스 결함은 발견되지 않았습니다. 준비 스크립트의 SQL 문자열 구문과 기준 서버 준비 대기만 수정했으며, 완료된 업무 게이트는 반복하지 않았습니다. Rust/TS·25언어 사용자 릴리스 원고를 보존하고 Native Debug436/Release436(각 ignored8), PostGIS50/50, Admin380/린트/빌드의 입력·로그·산출물 해시를 확인해 재사용했습니다. 이전 공통13·생명주기·기본키·전역 수준·레거시 receipt도 유지했습니다.

역사 정본1123개·원본·샘플242·초안/복구 키·캐시·기존 변경을 보존했습니다. 이전 기본키 fixture 데이터 해시는 유지됐고, 실제 쓰기는 새 시험 DB 두 개에만 발생했습니다. feature 잠금/변경 permit0을 확인한 뒤 소유 Native3개·GeoServer·PostGIS를 종료했습니다. 다음 생성 로드맵 항목은 ASSESS-STORE-003(GeoTIFF·COG 계약 검토)입니다. 전체 A단계·제품·외부 QA 인수 완료는 아니며 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: resources/verification/wfs-routed-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json,followup-profiles.json}.
