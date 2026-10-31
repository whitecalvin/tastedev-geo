from pathlib import Path
import json
ROOT=Path.cwd();RAW=ROOT/'resources/verification/ows-common-20261030';OUT=ROOT/'resources/verification/ows-common-qualified-20261030'
result=json.loads((RAW/'after-auth-final-results.json').read_text());assert result['equal']==40 and result['different']==20 and len(result['extra'])==7
OUT.mkdir(exist_ok=True)
body='''## OWS common contract assessment and fixes — 2026-10-30

**SCOPED_DEV_VERIFIED_WITH_BASELINE_FORMAT_FAILURE · ASSESS-OWS-001 · baseline6dea4c2 / 0.2.30 / Rust1.99.1 / Node24.22.2**. OWS KVP·디스패치·버전 협상·예외·전송·권한 계약을 Java 원본, Native 경로, Admin 연계와 검증 방법으로 분해했습니다. 기준은 GeoServer2.27.1/c7e6e87입니다. 원본 checkout의 현재 HEAD43aad8a가 다른 점을 확인해 고정 커밋의 Dispatcher·KvpUtils·RequestUtils·WCS RequestUtils blob을 추출하고 실제2.27.1 런타임의 JAR 해시·응답에 결합했습니다. 기준 버전을 현재 HEAD로 바꾸지 않았습니다.

Java String.trim 범위로 SERVICE·REQUEST·VERSION 앞뒤 공백을 처리하고 비공통 레이어/필터 원문과 중복 거부를 보존했습니다. WMTS 게이트웨이 REQUEST 공백의 별도 동작은 실측대로 유지합니다. WCS2의 빈/공백/소문자 SERVICE가 성공하던 결함은 권한 승인 뒤 검증하고 OWS2.0 네임스페이스·보고서 버전·locator·HTTP400으로 거부합니다. 검증 과정에서 발견한 익명401보다400이 먼저 나오던 순서 결함도 수정해 익명401·정책 거부403·허가된 진단400을 분리했습니다.

새 격리 GeoServer의 동일60조건에서 상태·Content-Type·루트 네임스페이스/버전·예외 code/locator 일치는 **23→40**, 확인된 차이17개를 해소했고 이전 일치23개의 회귀는0입니다. 부가7검사(실제 HTTP6+상태 해시1)에서 읽기·폼 POST·쓰기 거부·익명 거부와 데이터 보존을 확인했습니다. 최종 Native에서 기존 공개 모드126+수명주기6, Native/Admin HTTP63+응답 주입 브라우저3, 두 연결 실제 브라우저11을 재검증했습니다. 순수 Admin HTTP11은 변경 없는 입력/production 산출물 해시를 확인해 재사용하므로 기존 HTTP74의 현재 범위는 fresh63+reuse11입니다. 서로 다른 Native 후보 결과를 합친 전체 합격이 아닙니다.

공통 변경 뒤 전체 Rust Debug1134/제외28·전체 Clippy·workspace Release 빌드가 통과했습니다. 마지막 권한 순서 수정은 Server 전체 Debug275/제외8·Server Clippy·Release 빌드·관련 Release2로 재검증했고, 변경 없는 공통 crate Release15는 재사용했습니다. 다른 crate는 Server crate에 의존하지 않습니다. 변경 파일 포맷은 통과했지만 전체 rustfmt는 시작 때와 바이트가 같은 catalog_visibility.rs의 기존 서식 차이로 실패했습니다. 이를 전체 포맷 합격으로 표시하지 않습니다. Admin375·마지막 helper16·lint/production은 컴파일 입력과 실제 산출물 해시 확인 후 재사용했으며 Admin 재컴파일은0입니다.

남은 실측 차이는 **버전 협상9·예외 응답11, 총20개**입니다. 다음 공통 실행 단위는 **A-OWS-VERSION-NEGOTIATION**, 다음은 A-OWS-EXCEPTION-CONTRACT입니다. 짧은 버전·VERSION/ACCEPTVERSIONS/WMTVER 우선순위·WMTS 협상과 서비스별 파싱/실행 단계의 오류 봉투를 원본대로 맞춰야 합니다. XML/query+body 우선순위, 모든 OGC 버전·중복 변형·잘못된 escape, Capabilities 전체 자원/작업 목록·RGB·값 조회·성능·공식 적합성은 이번60조건의 합격 범위가 아닙니다. OWS-001 전체·A단계·A~F·제품 전체는 미완료입니다.

기존 변경·샘플242·이전 정본·실행 파일/심볼·초안·복구 키를 보존했습니다. .env 부재를 기록하고 이번에는 명시적인 격리 런타임·샘플·localhost 입력만 사용했습니다. 운영 endpoint·운영 DB·103서버를 접촉하지 않았습니다. 기존 i18n188/185·standalone 추적 경고는 미해결입니다. 패키지·설치·배포·QA·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/ows-common-qualified-20261030/RESULT.ko.md`, `contract-review.json`, `differences.json`, `checkpoint.json`. 아래는 당시 후보의 역사적 기록입니다.
'''
for name in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','apps/admin/IMPLEMENTATION_STATUS.md','docs/PRODUCT_COMPLETION_PLAN.md']:
    p=ROOT/name;s=p.read_text(encoding='utf-8-sig')
    if body.splitlines()[0] not in s:
        first,_,rest=s.partition('\n');p.write_bytes((first+'\n\n'+body+'\n'+rest.lstrip('\n')).encode())
(OUT/'RESULT.ko.md').write_bytes(('# OWS 공통 계약 검토·결함 수정\n\n'+body).rstrip().encode()+b'\n')
for name,line in [('.gitignore','\n# Qualified OWS evidence; private runtime fixtures remain ignored.\n!/resources/verification/ows-common-qualified-20261030/\n!/resources/verification/ows-common-qualified-20261030/**\n/resources/verification/ows-common-qualified-20261030/*/\n'),('.gitattributes','\nresources/verification/ows-common-qualified-20261030/** -text whitespace=blank-at-eol,blank-at-eof,space-before-tab,cr-at-eol\n')]:
    p=ROOT/name;s=p.read_text(encoding='utf-8')
    if 'ows-common-qualified-20261030/' not in s:p.write_bytes((s.rstrip()+'\n'+line).encode())
p=ROOT.parents[2]/'agents/dev-01/TASKS.md';s=p.read_text(encoding='utf-8-sig')
entry='''
## TASTEGEO ASSESS-OWS-001 — 2026-10-30

- 공통 계약을 분해하고 pinned GeoServer2.27.1/c7e6e87 blob+runtime을 결합. SERVICE/REQUEST/VERSION 공백·WCS2 SERVICE 검증 및 권한 승인 순서 수정. 동일60조건23→40 일치, 차이17 해소·회귀0. 남은 버전9/예외11을 별도 백로그로 등록.
- 전체 Rust Debug1134/제외28·Clippy·Release 뒤 마지막 Server 수정은 Debug275/제외8·Clippy·Release·관련 Release2 재검증, 공통 Release15 재사용. 변경 파일fmt PASS, 기존 catalog_visibility.rs 때문에 workspacefmt FAIL 유지·공개. 최종 Native 공개 모드126+수명주기6·HTTP63·브라우저14·부가7 확인, 변경 없는 Admin375/마지막16/lint/build/순수HTTP11 해시 재사용.
- 근거 sources/v1.0/tastedev-geo/resources/verification/ows-common-qualified-20261030. 다음 A-OWS-VERSION-NEGOTIATION, OWS/A~F 전체 미완료. 기존 변경·샘플·정본·복구 키 보존, 운영 접촉·패키지·설치·배포·커푸 없음.
'''
if entry.splitlines()[1] not in s:p.write_bytes((s.rstrip()+'\n'+entry).encode())
