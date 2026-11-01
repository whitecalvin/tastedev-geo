# Native38 PostGIS 생명주기 재검증 결과

## Native38 PostGIS 연결 생명주기 재검증 — 2026-11-01

**SCOPED_POSTGIS_LIFECYCLE_CURRENT_REVALIDATED · A-POSTGIS-CONNECTION-LIFECYCLE**. 기준 커밋82d685e/0.2.32의 Native38a1ac1c와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 검증했습니다. 원본 트리·297 JAR·런처15입력/클래스와 Native 입력·산출물 해시를 확인했고 새 루프백 PostGIS와 두 GeoServer 사본만 사용했습니다. 기존/운영 DB·원본 샘플·OS 신뢰 저장소는 변경하지 않았습니다.

전송/저장소 구성 요소34건과 연결 획득 취소·메타데이터 세션 단절2건이 Debug/Release 각각36건 통과했습니다. 별도로 Native/고정 JDBC TLS8쌍, JDBC 무응답 인증/TLS 제한 시간2조건과 실제 HTTP25건(DB 중단·재시작·연결 종료14,Native TLS5,GeoServer TLS6)이 통과했습니다. 정상 재조회 값이 일치했고 신뢰/호스트 거부·인증서 교체·잘못된 CA 후 같은 프로세스 복구와 전후 행 해시 동일성을 확인했습니다. Native의 연결 종료 취소와 GeoServer 관찰 결과·소요 시간을 별도로 기록했습니다.

TLS 양성 JDBC 대조의2초 로그인 예산에서08001/2265ms 실패를 보존했습니다. 진단 대조는2초/5초 모두 성공했고 양성 대조 예산만5초로 조정해 TLS 실패 단계부터 재개했습니다. 이를 제품 결함이나 TLS 거부 성공으로 계산하지 않았고 Native2초·무응답 JDBC1초 제한과 통과한 검증은 유지했습니다.

새 제품 결함/회귀가 없어 실행 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 변경 없는 Native 공통436/436·Clippy·Format·Release 실행파일과 Admin380/린트/빌드를 실제 해시로 재사용했습니다. PostGIS Clippy/Format은 변경 없는 지역 의존성 입력과 원본 로그 해시로 재사용했습니다. GeoTIFF2파일 변경은 이 의존성 범위 밖입니다. 기존 PostGIS50/50이나 쓰기/잠금/복구 전체를 이번36/36과 합쳐 현재 합격으로 승계하지 않습니다.

과거 정본1443개·원본/샘플242·초안/복구 키·캐시·이전 실행파일을 보존했습니다. 소유 Native·두 GeoServer·PostGIS를 종료했고 근거를 새 receipt에 연결했습니다. GeoTools 풀 대기와 Native 전체 연결 제한, JDBC require와 Native 검증 TLS, DB 오류 상태/XML, 풀 reload와 새 연결 CA 적용 방식의 차이는 유지합니다. 풀 동등성·DDL 자동 재발견·전체 WFS 쓰기/복구/UI·확장/community·전체 제품/공식 QA는 미완료입니다. 다음 실행 단위는 **A-COG-SOURCE-IDENTITY**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-lifecycle-native38-20261101/{RESULT.ko.md,summary.json,native-gates-final.json,candidate-http-results.json,tls-results.json,reference-timeouts.json,checkpoint.json}.

## 재현과 범위

setup.py는 새로운 검증 전용 cluster와 CA:false localhost 서버 인증서를 생성합니다. 매 DB 중지/재시작·인증서 변경 전 data_directory/소유 marker를 확인합니다. native-gates.py,reference-timeouts.py,http-lifecycle.py,tls-probes.py,tls-http.py,reference-tls-http.py를 구분해 실행했습니다. 연결 실패는 인증서 원인/hostname 전후 정상 대조와 실제 servlet TLS 진단으로 확인했으며 단순 설정 실패를 TLS 거부로 계산하지 않았습니다. JDBC 보조 프로브는 이전 소스-클래스 해시 연결이 없어 해당 보조 코드만 새로 컴파일하고 java-probe-binding.json에 연결했습니다. Native Release 실행파일은 재빌드하지 않았습니다.

원시 로그·응답·스크립트 원문은 raw-evidence.zip, 정규화본 연결은 raw-evidence-manifest.json에 보존합니다. private DB·키·CA 파일·사용자/연결 상태·서버 로그 폴더는 공개 archive에 포함하지 않습니다. 소유 PG 설정 변경은 새 cluster에만 적용하고 서버 인증서를 원래 검증 인증서로 복원했습니다. 새 제품 소스 변경이 없어 릴리스 노트에 별도 항목을 만들지 않았습니다.
