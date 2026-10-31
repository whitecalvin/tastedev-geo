# GeoServer3.x 공통 계약의 새 Native 후보 재검증

## 새 Native의 GeoServer3.x 공통 계약 재검증 — 2026-10-31

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋 `2e14c0b`, 버전0.2.31과 Native `81747d8f998558492ee0cc10baeda8b70545fad60c9725c0b781e6df391da057`를 보존했습니다. 소스 입력과 실행 파일 해시가 유지돼 개발 Release 실행 파일을 재빌드하지 않았습니다. GeoServer3.1.0-SNAPSHOT/43aad8a와 WAR fbf8bbc9의297 JAR·코어 트리·런처 바이트를 재확인하고 새 격리 사본에서 비교했습니다. extension/community와 원본 전체의 호환성은 확대하지 않았습니다.

공통627쌍은597일치/기존차이30이며 이전 후보와 선택 판정 차이는0입니다. 전체 XML/XSD·지도 RGB 동등성의 합격 수가 아닙니다. XML/권한/상태 보존9, 공통168·설정117·가시성126/후속6·워크스페이스282·legacy 기본 XML6, 새 Native/Admin HTTP63·응답 주입 실제 브라우저3을 확인했습니다. Windows Node loader URI와 격리 advertised origin 준비 실패는 기록하고 실패 단계만 재개했습니다.

Native 세 구성 요소 전체 Debug436·Release436(각 미실행8건 별도), 해당 전체 Clippy/Format을 현재 소스로 수행했습니다. 이미 유효한 Admin380·린트/빌드와 PostGIS Debug/Release42를 해시 확인 후 재사용했습니다. 실제 PostGIS WFS 쓰기198·FID/DB·잠금/복구 및 연결 삭제 UI10을 이번 실행으로 재인증하지 않았습니다. 이전 기록과 실행 파일은 보존합니다. 공통13개 단위만 새 후보 receipt로 연결하고 나머지 미검증 단위는 남깁니다.

로드맵 검증기가 receipt의 기준 버전·커밋을 검사하지 않던 결함을 재현·수정했습니다. 해시/게이트가 같아도 누락·다른 주버전·동일 버전의 다른 커밋을 거부하고, 기준 근거 파일이 연결된 경우 존재·SHA256·프로젝트 경계를 확인합니다. 도구 회귀20건 통과. 제품 런타임 소스 변경은 없고 사용자 변경 사항 원고도 보존했습니다.

근거: resources/verification/reference3-common-20261031/RESULT.ko.md. 생성된 로드맵의 다음 실행 단위는 A-POSTGIS-CONNECTION-LIFECYCLE입니다. 실제 DB 쓰기의 A-WFS-GLOBAL-SERVICE-LEVELS 및 legacy/routed·복구 재검증도 미완료로 유지하고 생성기의 의존성·위험 순서를 따릅니다. 전체 A단계·제품 완료나 공식 QA 합격은 아닙니다. 소유 Native/Admin/GeoServer를 종료했고 운영 데이터·기존 변경·키·과거 근거·캐시를 보존했습니다. 패키지·설치·운영 배포·버전/태그 변경·커밋/푸시는 수행하지 않았습니다.
