# WFS legacy 쓰기 검증 결과

## WFS 1.0·1.1 쓰기·잠금 — 2026-10-31

**SCOPED_WFS_LEGACY_WRITE_DEV_VERIFIED · A-WFS-LEGACY-WRITE-PROFILES**. main `6dea4c2` 위 기존 변경을 보존한 미커밋 후보입니다. 고정 GeoServer **3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb** 코어와 비교했으며 WAR의 fbf8bbc9 리비전·JAR297·호스트15 입력을 재확인했습니다. Native SHA256 `6501a32a923ccf032f94180a748b565bdfcfda03d600cf1c03fb6894febccf77`, Admin build `AUCS_TvrxYrHDIE168ahR`입니다. extension/community 동등성으로 확대하지 않습니다.

지원하는 단일 원자적 쓰기 백엔드에서 1.0·1.1 Insert·Update·Delete, XML/KVP LockFeature·GetFeatureWithLock, 직접 LockId, 분 단위 expiry, 기본 GML2/GML3.1 응답과 서비스 수준별 광고를 구현했습니다. 1.0 실행 실패는 롤백 후 FAILED, 1.1은 OWS 예외를 반환합니다. 1.1의 엄격한 EPSG URN 입력과 GML 출력 축 순서를 수정했습니다. 기존 WFS2 복구 저장 API는 1.x를 실행 전400으로 거부해 기존 복구 키와 결과 형식을 보존합니다.

최소 권한 PostGIS 역할에서 Native/기준 각각 업무108·추가24·FID/재투영10조건이 통과했습니다. Capabilities의 전역/피처 작업·GET/POST 바인딩·MIME12조건은 일치합니다. 기본 일반/잠금 GML8, 복구 API 버전 경계3, 기존 WFS2 업무96, 재시작/동시 설정60을 확인했습니다. legacy 선택 응답60일치/48차이, WFS2는68일치/28차이입니다. legacy48건은 기존 Native401/403 인증·권한 경계와 기준의 HTTP200 예외 차이이며, 기준의 타 쓰기 사용자 토큰 해제 허용도 따라 하지 않았습니다. 전체 XML/메시지/스키마가 같은 것으로 계산하지 않습니다.

회귀는 워크스페이스282·공통OWS168·설정버전117·모드126+생명주기6·동일 Native/Admin HTTP63+응답 주입 브라우저3이 통과했습니다. Debug WFS117·Server294(ignored8), 관련 Release125·적용 Clippy·변경 파일 Format·Release 개발 빌드·Admin 새 생산 설정 빌드·도움말6이 통과했습니다. 소켓 제한으로 실패한 Debug3건만 외부 권한에서 재개했고 나머지 통과 구간을 재사용했습니다. Admin 기존378검사/린트는 코드·설정·의존성 동일 해시 범위로 재사용했습니다. 과거 UI26은 현재 후보의 실제 UI 인수라고 주장하지 않습니다.

다음은 **A-WFS-ROUTED-WRITE-PROFILES**, 이후 **A-OWS-EXCEPTION-PROFILES**입니다. legacy의 전체 GML 스키마·예약 속성 이름·추가 형식/ID 생성 모드는 **B-WFS-LEGACY-PAYLOAD-PARITY**로 남깁니다. 혼합/다중 백엔드 원자성, 완전한 오류·페이로드 동등성 및 외부 인수는 미완료입니다. WFS-004·A단계·전체 제품 완료가 아닙니다.

과거 정본 409파일·샘플242·원본 구성·기존 변경·운영 데이터·초안/복구 키/캐시를 보존했습니다. 소유한 격리 서비스만 종료했고 DB/자료는 유지했습니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다. 정본: `resources/verification/wfs-legacy-write-qualified-20261031/RESULT.ko.md`. 아래 이전 섹션은 각 당시 후보의 역사적 기록입니다.
