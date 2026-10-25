# 탭별 연결 고정과 지도 상태 보존

기준: main ffba948d7f2e45374967e9ff7658d4e92a3b3d49, 0.2.26, 미커밋 Admin 구현. 운영 서버/데이터는 접근·변경하지 않았습니다.

탭 이동은 등록된 연결 ID만 URL에 전달합니다. Next Proxy는 서버 렌더링의 연결을 고정하고 기존 링크는 시작 탭의 연결을 상속합니다. 클라이언트 API 호출은 명시한 정리/저장 대상 헤더를 덮어쓰지 않습니다. 연결 ID가 비거나 중복·미등록·삭제 상태면 기본 서버로 대체하지 않습니다. 서버 주소와 인증 값은 서버의 기존 연결 저장소에서만 조회합니다. 기존 사용자 역할을 적용하며 새 연결별 ACL을 제공하는 작업은 아닙니다.

원인과 수정:
- 기존 탭 이동이 기본 연결 쿠키 변경과 전역 로딩을 사용했습니다. 탭/트리 이동과 명시적 기본 연결 선택을 분리했습니다.
- 복원된 OpenLayers의 초기 이동 이벤트가 조회 결과를 지웠습니다. 실제 중심/배율 변경 때만 무효화합니다.
- Request를 생략한 읽기 API의 계정 검사 누락을 실제409 실패로 확인했습니다. 공통 인증 검사에서 수신 헤더의 계정 식별자를 검사합니다.
- 중복 연결 파라미터와 연결 요약의 id/연결 대상 불일치를 함께 차단했습니다.

검증: 실제 Chromium 16개 시나리오, Admin324 테스트, lint 경고0, production/TypeScript PASS. 개발/운영 빌드 개념이 없는 Node 테스트는 동일 검사를 중복하지 않았습니다. 전체 테스트 임시 파일 rename EPERM은 실패한 파일만 권한 환경에서 재개했고, 최종 공통 인증 변경 후324개를 갱신했습니다. 실행 중인 소유 standalone의 EBUSY는 소유 런타임 종료 후 빌드 단계에서 재개했으며, 샌드박스에서 멈춘 빌드의 캐시는 삭제하지 않았습니다.

- two actual map tabs restore layer style opacity and GetFeatureInfo without default writes or full loading
- real upstream selection independent of cookie
- legacy browser fetch remains bound without Referer
- old real map response discarded after tab switch
- old real GetFeatureInfo response discarded after tab switch
- reload keeps pinned connection and state
- legacy page navigation and server-rendered dashboard keep tab connection
- light and dark map tab views
- viewer read allowed write forbidden and account map state isolated
- previous account request rejected
- relogin restores only original account state
- actual cryptographically valid expired session blocked and redirected
- expired session relogin preserves own tab state
- unknown and empty bindings never fall back to default
- deleted connection blocked while other connection remains usable
- duplicate browser page binding blocks view and implicit request without default fallback

재사용: 122개 Native .rs 소스·81개 기존 정본·242개 샘플 해시 확인. Cargo 차이는 기존 릴리스0.2.25→0.2.26 버전 항목뿐입니다. Native217/251·스타일48·범례29는 기존 소스/입력 근거로 보존하며 이번 후보의 새 전체 회귀 합격 주장은 아닙니다. 브라우저 요청은 현재 기존 실행 파일과 별도 GeoServer 데이터 복사본에서 검증했습니다. 입력 해시와 실제 빌드 ID는 input-manifest.json에 있습니다.

검증 하네스의 반복 getImageData 읽기가 Chrome의 캔버스 처리 방식 전환을 유발한 경우는 단일 PNG 캔버스 스냅샷으로 분리했습니다. 동일 서버 이미지 응답·BBOX·현재 캔버스를 함께 비교하며 이 하네스 보완으로 제품 소스를 바꾸지 않았습니다.

격리: 로컬3350/18992와 102번 개발 장비의 전용18993. 기존 참조 Java/JAR·폰트·샘플을 복제해 사용했습니다. 운영103번·공개 도메인·설치 서비스는 변경하지 않았습니다. 소유 런타임만 종료하고 데이터·캐시·이전 근거를 보존합니다. raw state/비밀번호/토큰/세션 암호문/CDP 주소/런타임 로그는 정본에 포함하지 않습니다.

제한: 패키지 생성·설치·업그레이드·배포·독립 QA·IdP는 수행하지 않았습니다. 탭은 지도 상태를 복원하며 재진입 시 필요한 지도 이미지 조회는 수행합니다. 모든 화면을 메모리에 상주시킨다는 의미가 아닙니다.
