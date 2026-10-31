# 전역 서비스 비활성 버전 구현·검증 결과

2026-10-31 · A-OWS-CONFIGURED-VERSIONS · **전역 범위 개발 검증 완료**

WMS·WFS·WCS의 원본 enabled/disabledVersions 설정 가져오기, REST JSON/XML 읽기·부분 저장·빈 목록 초기화, 저장 후 재시작 복구를 구현했습니다. 잘못된 입력은 기존 상태를 보존하며 거부합니다. 확장자 없는 XML 설정 PUT의 미디어 처리와 Admin의 HTTP200 오류 정상 표시 결함도 수정했습니다. 서비스 화면과 대시보드에는 실제 협상 버전을 표시합니다.

기준: GeoServer3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb. WAR의 fbf8bbc9 리비전은 변경하지 않았으며 코어 소스/JAR297/호스트의 동등성에 한정합니다. 현재 main6dea4c2 위 기존 변경을 포함한 미커밋 후보입니다.

- Native SHA256: `2e7b02614e0a70dbe7ceacea750848eca2a7c4b2fd43b16da7e6df7c68d1d999`
- Admin build: `l7UzGMvvnU9FlmMIjM9IE`; Node24.22.2.
- 새117/117일치(KVP72/XML16/REST 상태·목록29), 기존168/168유지.
- 모드126/수명주기6, HTTP63/주입 브라우저3, 실제 Native·GeoServer 두 연결 브라우저18/오류0, 원본 설정 가져오기5.
- 조회 전용 거부·인증 우선·잘못된 설정 무변경·부분 갱신·재시작·빈 목록 해제 확인.
- Debug 전체 실행 후 최종 변경 구성 요소 재검증, Clippy, 최종 Release 빌드, 관련 Release12, Admin377 고유 테스트/lint/production build 통과. 재사용 범위와 로그는 gates-final.json 참조.

초기 잘못된 Version XML 객체 모양의101건은 진단 보존용이며 합격 판정에서 제외했습니다. reference-configured-valid101 + reference-xml16을 기준으로 삼았습니다. 저장 빈 응답의 MIME와 전체 설정 payload는 동등성 판정에 포함하지 않았습니다. 지도 RGB·문서 원문 동등성 시험도 아닙니다.

다음은 **A-OWS-WORKSPACE-SERVICES**: 원본의 워크스페이스별 서비스·버전 정책과 전역 대체를 실제 측정하고 구현합니다. 이후 A-OWS-EXCEPTION-PROFILES가 남습니다. WFS/WCS XML VERSION 생략 동작은 버전 비활성 목록을 따르지 않는 관측 사례가 있으므로 접근 통제에는 enabled·인증·레이어 권한을 사용합니다. WMTS/GWC 버전 정책은 미검증입니다.

전체 rustfmt 기존 catalog_visibility.rs 실패, strict i18n188/185와 standalone 추적 경고는 남습니다. 변경7파일 fmt만 통과했습니다. OWS-001·A단계·A~F·전체 제품 완료가 아닙니다. 기존 변경·운영 데이터·샘플242·과거 정본471개를 보존했고 패키지·설치·운영 배포·버전/태그 변경·커푸는 수행하지 않았습니다.

설정·마이그레이션 안내: resources/guides/ows-configured-versions-20261031/README.ko.md.
