# 혼합·다중 저장소 WFS 쓰기 검증 결과

## 혼합·다중 저장소 WFS 쓰기 — 2026-10-31

**SCOPED_WFS_ROUTED_WRITE_DEV_VERIFIED · A-WFS-ROUTED-WRITE-PROFILES**. 초기 `266e536` 및 동시 사용자 출시 커밋 `75dd52a`의 변경·0.2.31을 보존한 미커밋 후보입니다. 고정 GeoServer **3.1.0-SNAPSHOT/43aad8a** 코어와 비교했습니다. WAR의 fbf8bbc9 리비전 및297 JAR·호스트15·클래스 동등성 경계는 유지하며 extension/community로 확대하지 않습니다. Native SHA256 `109bfd57654452a524d1c4012aad42087f17f721d86eb13e2f345591c9fc02fc`, Admin build `m-OAMxlN6W1uFRWyhZRiY`입니다.

읽기 전용 샘플이 있어도 실제 쓰기 대상을 선택하며 같은 백엔드 두 저장소를 원자적으로 커밋·롤백합니다. 서로 다른 DB의 한 요청 변경은 첫 쓰기 전에 차단합니다. 여러 미매핑 PostGIS 원본을 POSTGIS_URL 하나로 합치던 위험을 제거하고 명시적 secretReference를 적용했습니다. 토큰만 해제할 때 쓰기 DB를 열지 않으며 계정 소유권을 유지합니다. 기존 복구 키가 DB별로 분할되지 않도록 복구 API는 유일한 쓰기 백엔드에서만 허용합니다. 최초 복구 응답에만 커밋 뒤 버전 속성이 붙던 결함을 수정하고 기존 저장 결과·원래 키를 보존했습니다.

최소 권한 두 DB·같은 백엔드 두 저장소·SELECT 전용 저장소에서 Native/기준 **각198조건 PASS**입니다. 선택 응답은117일치/81차이이며72건은 인증·권한 봉투,3건은 독립 DB 요청 사전 거부,6건은 기존 WFS2 오류 상태·코드 차이입니다. 성공 수를 완전한 XML 호환성으로 계산하지 않습니다. 응답 FID/실제DB18쌍과 같은FID HTTP조회18건, 잠금 소유권33건, 복구·응답 유실·재시작·기존 키/계정 격리18건을 확인했습니다. 전체 복원 세트/DB중단 인수나 사용자 정의 쓰기 역할 전체는 아닙니다.

현재 회귀: 워크스페이스282·공통OWS168·설정117·WFS2업무96·모드126/수명6·동일 Server/Admin HTTP63/응답주입 브라우저3 PASS. WFS2 선택 응답은68일치/28기존 차이입니다. Debug 고유459·제외11, 관련 Release144, 적용 Clippy·Format·Release 개발 빌드 및 Admin0.2.31 빌드·검사378·린트가 통과했습니다. 소켓 제한 실패1건만 외부 권한으로 재개했습니다. 추가 출시 typecheck 오류는 테스트 fixture의 ArrayBuffer 타입만 수정하고 현재 typecheck·관련9검사·린트를 통과했습니다. 테스트 파일만 바뀌어 기존 Admin 런타임 빌드는 재사용합니다. 단계 전체 완료 게이트가 아닙니다.

다음 로드맵은 **A-OWS-EXCEPTION-PROFILES**입니다. **D-MULTI-BACKEND-EDIT-RECOVERY**에 다중 DB 복구 키 대상 바인딩·세대/유지보수·복원 조정·Admin 차단 안내를, **B-WFS-LEGACY-PAYLOAD-PARITY**에 전체 GML/형식 동등성을 남겼습니다. WFS-004·A단계·전체 제품 및 사용자 설치 인수는 미완료입니다.

과거 정본405파일·샘플242·기존 변경·운영 데이터·원본·초안·복구 키·캐시를 보존했습니다. 소유 격리 PostGIS만 종료하고 최종5엔드포인트의 부재를 확인했으며 DB 자료는 유지했습니다. 운영103 변경·패키지·설치 시험·배포·버전/태그 변경·커푸는 하지 않았습니다. 정본: `resources/verification/wfs-routed-write-qualified-20261031/RESULT.ko.md`. 아래 기록은 당시 후보의 역사입니다.

원문 검증 스크립트·로그와 요청/응답은 raw-evidence.zip에 바이트 단위로 보존했습니다. 공개 텍스트는 공백만 정리한 검토본이며 정확한 재현에는 원문 아카이브를 사용합니다. private 하위 인증·키·세대·DB 자료는 공개하지 않습니다.
