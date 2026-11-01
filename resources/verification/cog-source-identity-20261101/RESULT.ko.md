# COG 원본 안전성 구현·검증 결과

## COG 원본 버전 고정과 취소 보호 — 2026-11-01

**SCOPED_COG_SOURCE_IDENTITY_DEV_VERIFIED · A-COG-SOURCE-IDENTITY**. 기준 커밋e995cd2/0.2.32에서 원격 COG 읽기의 길이만 확인하던 결함과 메타데이터/데이터 재열기 사이 원본 버전 미연결, 실패 요청 미계수, 진행 중 I/O 취소 공백을 수정했습니다. 새 개발 Native 후보는0098e374이며 이전38a1ac1c 실행파일은 보존했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9 기준과 실제 WAR·297 JAR·런처 입력은 유지했습니다.

강한 ETag·원본 길이·선택적 Last-Modified를 저장소/clone/재열기에 고정하고 이후 범위에 If-Match를 보냅니다. 원본 교체·검증자 변경·누락/weak ETag·잘못된 상태/범위/길이·인코딩 응답은 차단합니다. 실패한 시도도 요청 예산에 포함하고 자동 재시도와 실패 reader의 캐시 재사용을 막습니다. 원본이 달라지면 메타데이터와 래스터 모두 거부하며 명시적으로 새 저장소를 열어야 합니다. 기존 HTTPS·모든 DNS 주소 공개 여부 검사·주소 고정·프록시/리다이렉트 금지·크기/캐시/요청 상한은 유지했습니다.

실제 loopback HTTP fault server와 RasterStore 메타데이터/데이터 API로 Debug28/Release28·Clippy/Format을 통과했고 Server 개발 Release 빌드도 완료했습니다. 4종 원본 변경·11종 잘못된 응답·헤더/본문 취소와 저장소 재사용, 동일 길이 TIFF의 새 위치/픽셀을 확인했습니다. cfg(test)에만 기존 테스트 접근을 유지했고 production API는 private HTTPS를 요청 전 거부했습니다. OS DNS blocking 호출은 백그라운드에서 마칠 수 있으나 호출자는 제한/취소 뒤 기다리지 않으며 취소된 조회는 HTTP를 시작하지 못합니다. 실제 OS resolver hang을 주입한 검증으로 확대하지 않습니다.

컴파일 인자 누락·Windows 테스트 socket의 nonblocking 상속/정리 panic·HTTP client/runtime 수명·린트·줄바꿈 실패 기록을 보존했습니다. 테스트 socket을 명시적으로 blocking 처리했고 client는 실제 요청의 runtime 안에서 생성합니다. 형식 단계의 CRLF/LF만 바뀐 입력은 정규화 해시로 확인해 성공한28/28·Clippy를 재사용하고 실패 Format/미실행 빌드부터 재개했습니다. 변경 없는 Admin380/린트/빌드는 입력/산출물 해시로 재사용했습니다. 사용자 원고25언어에 강한 ETag 필수·원본 변경 거부·취소 처리를 추가하고 이전 항목을 보존했습니다.

과거 정본1562개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 Native·운영 데이터를 보존했습니다. 이번 runtime 검증은 COG 어댑터의 실제 HTTP/디코더/API 범위입니다. 새 Native의 전체 Server·Admin·GeoServer 공통 계약이나 두 브라우저·원격 COG plugin/settings/auth 동등성으로 승격하지 않았습니다. 진정한 원본 window I/O·넓은 래스터 메타데이터/보간·Admin/생명주기·확장/community·전체 제품/공식 QA는 미완료입니다. 실제 생성된 다음 항목은 **A-REFERENCE3-REVALIDATION**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/cog-source-identity-20261101/{RESULT.ko.md,summary.json,gates-final.json,artifact.json,raw-evidence-manifest.json,checkpoint.json}.

## 사용 계약과 검증 범위

기존 open_cog API는 유지하며 강한 ETag를 제공하는 원본만 지원합니다. Last-Modified만 있거나 weak ETag인 원본은 동일 길이/같은 시각 교체의 안전성을 보장할 수 없어 거부합니다. 검증자는 공급자가 HTTP strong-validator 계약을 지킨다는 전제이며 내용의 암호학적 증명으로 해석하지 않습니다. 원본을 변경한 뒤에는 저장소를 명시적으로 다시 열거나 등록/설정 reload로 새 인스턴스를 만들어야 합니다. 기존 인스턴스와 clone의 스키마는 자동으로 새 버전에 덮어쓰지 않습니다.

HTTP 오류 뒤 같은 reader는 무효화됩니다. 취소는 해당 작업에 적용되며 새 context로 같은 원본을 다시 읽을 수 있습니다. 취소 오류를 Interrupted로 반환해 read_exact가 무한 재시도하지 않도록 비재시도 오류를 사용합니다. 네트워크 오류는 외부 URL/자격 값 없이 기존 StoreError Backend/Cancelled 계약으로 전달합니다. 원본 요청/회신 값은 자동으로 설치된 Server나 운영 연결에 주입하지 않았습니다.

28건은 Rust 검사 수입니다. 표 기반 여러 조건과 이전18검사를 중복 합산하지 않으며 제품 완성률도 아닙니다. 최초 실패·원시 로그는 archive에 있고 공개 검토본의 공백 정규화는 manifest로 연결합니다. 최종 상태/설명 문서는 archive 이후 생성된 문서이며 documentation-index.json과 final-audit.json의 해시로 검증합니다. 실제 공개 HTTPS 호스트를 호출한 외부 인수나 GeoServer remote COG plugin 비교는 수행하지 않았습니다.
