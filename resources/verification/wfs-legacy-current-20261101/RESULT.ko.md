# 현재 후보의 WFS 레거시 쓰기·잠금 검증

## 현재 후보의 WFS 레거시 쓰기 검증 — 2026-11-01

**SCOPED_LEGACY_WRITE_CURRENT_REVALIDATED · A-WFS-LEGACY-WRITE-PROFILES**. 커밋0e9f0d3/0.2.32, Native5f130f7c를 재사용하고 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 새 data_dir로 실행했습니다. 새 전용 PostGIS DB의 독립 스키마와 최소권한 역할에서 WFS1.0/1.1 BASIC·TRANSACTIONAL·COMPLETE의 실제 CRUD·XML 잠금108조건/제품, Capabilities12쌍, GML2/3 좌표·FID 왕복10조건/제품을 확인했습니다. 실제 조회에 성공한 reader와 익명 쓰기/잠금 거부를 확인했습니다.

Capabilities12쌍은 일치했고, 업무 선택 응답108쌍은60일치/48권한 오류 형식 차이입니다. 추가 KVP·두 쓰기 계정·소유권·원자성24조건/제품과 익명 잠금 거부·소유 토큰 저장·커밋 후 잠금 해제16조건/제품을 통과했습니다. Native는 타 계정의 잠금 해제를 차단하지만 GeoServer는 허용하는 기존 보호 차이를 유지했습니다. 이 차이를 동등성으로 계산하거나 Native 권한을 완화하지 않았습니다.

실제 SQL CHECK 실패는 Native/GeoServer 각각4건이며, 두 버전×세 수준×두 제품의 롤백12조건에서 각 요청 전후 DB 스냅샷이 같았습니다. 모든12조건 통과 후 전체 행 대조가 의도된 소유권 보호 차이의 seed 상태와 재투영의 sub-ULP 차이 때문에 실패했습니다. 실패 상태를 보존하고 최종 비교만 의미별로 정정·재개했습니다. 투영 좌표는 명시적1e-7 허용 오차이며 바이트 동등성 주장이 아닙니다. 최초 준비 단계의 sandbox 루프백/프로세스 종료 후에도 소유 cluster만 재시작하고 DB 생성 이전 단계부터 이어갔습니다.

새 제품 실행 소스 결함은 발견되지 않아 Rust/TS·25언어 릴리스 원고를 변경하지 않았습니다. 동일 입력·로그·산출물 해시를 대조해 Native Debug436/Release436(각 ignored8), PostGIS50/50, Admin380/린트/빌드를 재사용했습니다. 기존 공통13·생명주기·기본키·전역 서비스 수준 receipt를 보존하고 이번 레거시 receipt만 갱신했습니다. 전체 GML/출력 형식·오류·라우팅/다중 DB·UI/외부 인수는 완료가 아닙니다.

원본·샘플·초안/복구 키·캐시·역사 정본1025개를 보존했습니다. 기존 기본키 fixture 데이터 해시는 변하지 않았고 실제 변경은 새 시험 DB에만 발생했습니다. 활성 feature 잠금/변경 permit0을 확인하고 소유 Native·GeoServer·PostGIS를 종료했습니다. 다음 로드맵 항목은 A-WFS-ROUTED-WRITE-PROFILES입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/wfs-legacy-current-20261101/{RESULT.ko.md,summary.json,checkpoint.json,followup-profiles.json}.
