from pathlib import Path
import hashlib, json

R = Path.cwd()
E = Path(__file__).resolve().parent
read = lambda p: json.loads(p.read_text(encoding='utf-8'))
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
def save(p, data):
    p.write_text(json.dumps(data, ensure_ascii=False, indent=2)+'\n', encoding='utf-8', newline='\n')

s = read(E/'summary.json')
report = read(R/'docs/compatibility/product-roadmap.json')
assert report['implementationUnits']['A-REFERENCE3-REVALIDATION']['status'] == 'dev_verified_bound'
assert report['implementationUnits']['A-POSTGIS-PRIMARY-KEY-DISCOVERY']['status'] == 'dev_verified_bound'
next_id = next(t['id'] for t in report['backlog'] if t['executable'])
progress = report['progressAccounting']
body = f'''## Native0.2.34 공통 계약 재검증과 진척 표시 정정 — 2026-11-02

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 현재 실행 항목의 A는 공통 계약 재검증 영역입니다. 전체 제품이 A까지만 구현됐거나 B~F의 기능을 처음부터 개발해야 한다는 뜻이 아닙니다. 기존 지도·스타일·조회·편집·발행·SSO·복구·운영 진단의 구현·검증 이력을 보존합니다. 아래 과거 시점의 기록은 당시 후보의 결과이며, 이 머리글과 현재 생성 보고서가 최신 판정을 설명합니다.

기준 커밋{s['baselineCommit'][:8]}/0.2.34, Native **{s['nativeSha256']}**, 격리 Admin **{s['adminBuildId']}**입니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 297JAR·15런처 입력을 확인했습니다. 같은 요청627조건 중597동일/기존 차이30이며 이전0.2.33 후보 대비 정규화 판정 변화0입니다. 공통168, 설정117/추가6, HIDE·CHALLENGE·MIXED126/추가6, 워크스페이스282, 레거시 기본XML6, XML 안전성9를 확인했습니다. 차이30은 WMTS 별칭16·엄격한 네임스페이스8·WCS AcceptFormats6으로 유지하고 B-OWS-DATA-MEDIA-PROFILES에 연결합니다. 누락된 기준 어댑터를 따라 동작을 제거하거나 안전 검사를 완화하지 않았습니다.

현재 Server/GeoPackage Debug412·Release412(각9 ignored)·엄격Clippy를 확인했습니다. 기존 Native 개발 실행 파일은 실제 산출물과 현재 소스 해시를 대조해 재사용했습니다. WFS/OWS134/134는 의존성 폐쇄·소스·도구·잠금 의존 그래프와 버전 메타데이터 차이를 확인해 재사용했습니다. Admin은 원본 앱과 분리한 소스 복사본에서380테스트·린트·새 webpack production 개발 빌드를 통과했습니다. 실제 격리 HTTP63건과 Chromium 응답 주입3건을 확인했으며 전체 두 브라우저 업무 인수로 확대하지 않습니다. 소유 프로세스 종료를 확인했습니다.

이미 현재0.2.34에서 성공한 PostGIS 기본키의 Debug28/Release28·실제 탐색1/1·WFS6쌍·익명3쌍 거부는 원래 입력·산출물 해시가 유지돼 반복하지 않았습니다. 보고 도구 수정은 판정 함수4개의 AST가 동일함을 확인하고 새 보고 회귀30건을 실행했습니다. 원래 영수증과26건 결과는 그대로 보존하고, 새 정책 연결 영수증에서 보고 입력 변경과 백엔드 근거 재사용을 명시했습니다. 이 재사용으로 연결 수명/TLS/쓰기 검증까지 합격 처리하지 않습니다.

보고 모델은 기존 구현 선언·보존된 한정 통과 기록·현재 후보 검증·실제 격차를 분리합니다. 221개 조사 항목과 생성 백로그{progress['scheduledItems']}개는 미구현 기능 수나 완성률이 아닙니다. 원천에 선언된 상태 집계는 {progress['declaredImplementationStatuses']}이며, 보존된 한정 통과 기록은{progress['retainedScopedPassRecords']}개입니다. 이 숫자 역시 전체 기능 완료 수가 아닙니다. 계약 범위 미분해와 미구현을 구분하며 현재 근거 무효화가 과거 구현 취소로 표시되지 않게 했습니다. 설명은 docs/compatibility/PROGRESS_SEMANTICS.ko.md에 연결했습니다.

새 애플리케이션 결함은 관찰되지 않았습니다. 변경은 검증·진척 보고 도구와 문서이며 사용자용 기능 변경이 없어 기존 출시 원고를 보존했습니다. 실제 미구현·부분 구현·호환 차이와 확장/community·성능/내구성·외부 인수의 잔여 범위를 전체 계약별로 확정해야 합니다. 현재 표의 미분해 항목을 전부 미구현으로 계산하지 않습니다. 전체 제품 완료, 전체 지도/스키마/GML 동등성, 전체 Admin 업무, 다른OS와 공식QA는 선언하지 않습니다.

다음 의존성 실행 지점은 **{next_id}**입니다. 기존 변경·운영 데이터·샘플·초안·복구 키·유효한 과거 근거·캐시는 보존했습니다. 패키지·설치·운영 배포·버전/태그 변경·커푸는 수행하지 않았습니다.

근거: resources/verification/reference3-v034-current-20261102/{{RESULT.ko.md,summary.json,candidate-delta.json,progress-policy-proof.json,checkpoint.json,final-audit.json}}.

'''
paths = ['IMPLEMENTATION_PLAN.md', 'IMPLEMENTATION_STATUS.md', 'RELEASE_READINESS.md', 'docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
    p = R/name
    text = p.read_text(encoding='utf-8')
    assert body.splitlines()[0] not in text
    p.write_text(body+text, encoding='utf-8', newline='\n')
(E/'RESULT.ko.md').write_text('# A-REFERENCE3-REVALIDATION\n\n'+body.rstrip()+'\n', encoding='utf-8', newline='\n')
checkpoint = read(E/'checkpoint.json')
checkpoint.update(next=next_id, nextReason='Current candidate scoped receipts and dependency order; not a whole-product implementation stage.', progressAccounting=progress)
save(E/'checkpoint.json', checkpoint)
paths += ['docs/compatibility/PROGRESS_SEMANTICS.ko.md', 'docs/compatibility/product-roadmap.json', 'docs/compatibility/product-roadmap.md', 'docs/compatibility/product-scope.json', 'docs/compatibility/product-source-snapshot.json']
save(E/'documentation-index.json', {'documents': {n: sha(R/n) for n in paths}, 'resultSha256': sha(E/'RESULT.ko.md'), 'next': next_id, 'wholeProductComplete': False})
print(json.dumps({'next': next_id, 'currentCommonUnits': 13, 'primaryBackendScopeReused': True, 'progressAccounting': progress}), flush=True)
