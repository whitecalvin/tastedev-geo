# 현재 후보 공통 계약 재검증의 범위

시작 커밋93b16ca, 제품0.2.32, Native5f130f7c, Admin 빌드 Jra2X8n7RyXMt9HfjrTeo를 고정한다. 실행 파일을 다시 만들거나 버전·태그를 변경하지 않는다. artifact-reuse.json과 preservation-reuse.json의 실제 파일·해시를 확인해 기존 실행 파일, Admin380/린트/빌드, PostGIS Debug50/Release50·TLS 근거를 재사용한다. 다른 후보의 검사를 합쳐 전체 제품 합격으로 만들지 않는다.

기준은 GeoServer3.1.0-SNAPSHOT 소스43aad8a81dec0d5376ad58f7929b3cac60a7dbbb이다. 실행 WAR의 원래 revision fbf8bbc9e2c82271c1129fc77effbb09b1f20ae3을 수정하지 않는다. 두 소스의 고정 코어 트리와 실행 WAR/JAR297·런처15입력/클래스 바이트의 대응은 core-equivalence.json, input-audit.json으로 확인한다. 이 범위를 extension/community 전체의 동등성으로 확대하지 않는다. GeoServer2.27.1을 현재 판정 기준으로 사용하지 않는다.

## 실제 실행과 재사용의 구분

- 새 GeoServer 사본은 고정 Git 객체의 data/release에서 만들고, 새 Native 사본은 해시가 유지된 프로젝트 샘플에서 만든다. 권한·버전·워크스페이스·카탈로그 설정은 이 사본에서만 변경한다. 운영 연결 환경 변수는 자식 프로세스에서 제거한다.
- 627쌍은 같은 HTTP 요청의 상태·MIME·XML root/version·오류 코드/locator와 선택된 공개 여부를 비교한다. 597일치/기존차이30이며 이전 후보와의 선택 판정 변화는0이다. 전체 XML/XSD·오류 문구·이미지 RGB 동등성의 합격 수가 아니다.
- 공통168, 버전 설정117/후속6, 가시성126/후속6, 워크스페이스282, 레거시 기본 XML6은 해당 고정 환경에서 만든 원본 기준 응답을 해시 확인 후 재사용하고 현재 Native를 새로 실행해 대조한다. 원본 GeoServer 자체도 새 사본에서627쌍의 기준 요청을 다시 실행한다.
- Admin HTTP63은 실제 새 Native와 현재 standalone Admin을 연결한다. Chromium3조건은 크기 제한·오류 본문 제한·이전 대상 응답의 혼입 차단에 대한 실제 브라우저 fetch 검사다. 두 사용자의 전체 발행/편집 GUI 인수나 연결 삭제 UI10을 대신하지 않는다.
- 전체 적용 구성 요소는 tastegeo-server·tastegeo-wfs·tastegeo-ogc-common이다. Debug·Release와 Clippy/Format의 최종 exit/수량은 native-gates-final.json 및 summary.json에서 확인한다. 명시적 ignored8은 실행한 것으로 합산하지 않는다.
- 변경되지 않은 로드맵 도구/테스트의20건은 입력·로그 해시로 재사용한다. 이전 PostGIS 쓰기198·전체 복구·삭제 UI10을 새 후보의 성공으로 재표시하지 않는다. 기존 기본키 계약의 전체 Native WFS6 재검증도 별도 범위로 유지한다.

## 근거와 재개

run-gates.py는 독립적인 격리 사본의 HTTP 게이트를 실행하고 gates-progress.json에 기록한다. native-gates.py는 기존 target/release-gate 캐시를 사용한다. 실패하면 마지막 성공 게이트와 변경 입력을 먼저 확인하고 실패/무효화 지점만 재개한다. 이미 통과한 실행을 반복하거나 target을 지우지 않는다.

bootstrap-manifest.json은 복제한 검증기의 원본·실행본 해시와 고정 fixture의 출처를 연결한다. Windows Node loader는 file URI로 지정하고 Admin 경로는 현재 빌드로 연결한다. 원시 로그·응답은 raw-evidence.zip에 보존하고 검토용 텍스트 정규화와의 관계를 별도 manifest로 남긴다. auth·registry·사용자·쿠키·런타임 상태 디렉터리는 공개 archive/커밋에서 제외한다.

기존 원본·샘플·초안·복구 키·캐시·역사 근거를 보존한다. 패키지·설치·업그레이드 시험·운영 배포·공식 QA는 이 개발 검증의 범위가 아니다. 새 제품 결함이 확인되지 않으면 사용자용 변경 사항 원고를 그대로 보존한다.
