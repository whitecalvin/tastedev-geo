# 검증 하네스 재개

실행 원본은 제품 루트의 resources/verification/publication-wizard-20261020에 있다. 이 guides 폴더는 안전한 검토용 사본이다. 실제 실행은 verification 원본을 사용하며 기존 actual-1~4 대신 존재하지 않는 새 실행 폴더 이름을 지정한다. guides에 시험 계정파일·DB클러스터를 생성하지 않는다. 원본이 없으면 필요한 mjs를 같은 깊이의 verification 작업 폴더로 복사해 사용한다.

gates의 JSON은 실제 file/args/cwd·시각·exit·원본 로그 해시를 기록한다. 재사용 전 source-inputs·artifact-inputs와 컴파일 입력을 확인한다. Native는 기록한0.2.15 실행 파일/해시, Admin은0.2.17 최종빌드와 BUILD_ID를 사용했다. 동작 소스가 같은 Native와 버전 메타데이터 차이는 native-reuse.json에 분리했다.

postgis.mjs는 기존 검증 vendor의 PostgreSQL/PostGIS 실행 도구로 새 소유 클러스터를 만들며 같은 디렉터리를 덮어쓰지 않는다. setup 성공 뒤 중단된 시험을 재개할 때는 먼저 기존 소유 PG 상태·5578·실제 data_directory를 확인한다. 초기화를 다시 실행하지 않는다. 이번 원본 클러스터는 종료 상태이며 PG_VERSION과 원본 로그를 보존했다.

실행 계정은 실제 WFS/지도용 DB 조회 권한만 가진다. 원본 점 테이블 체크섬은 작업 전후 일치한다. 뒤늦게 추가한 별도 테이블은 fixture 조치이며 Native 재로딩을 거쳐 확인 단계만 복구했다. 제품의 자동 스키마 갱신으로 해석하지 않는다.

실제 장애 검사는 별도 Native6960·프록시6961·Admin3340·PostGIS5578과 두 독립 Chromium을 사용했다. proxy는 실제 응답을 버리거나 보류하며 성공 응답을 합성하지 않는다. 원래 응답을 읽기 전/후 오류의 차이를 유지한다. 진행 JSON과 trace를 비교하고 통과한 업무 검사는 반복하지 않는다.

actual-1의 성공4, actual-2의 준비 중복1/신규5, actual-3의 신규1, actual-4의 신규12가 고유22다. 실패 스크립트/로그는 당시 가정과 결과를 보존한 자료이며 전체를 다시 실행할 필요가 없다. 사용자 운영 데이터·운영 프로세스·설치 패키지를 대상으로 실행하지 않는다.
