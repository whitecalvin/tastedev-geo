"""Freeze measured3.x common exception contracts without rewriting historical evidence."""
from pathlib import Path
import ast,hashlib,json,re,shutil,zipfile
ROOT=Path(__file__).resolve().parents[3]
RAW=Path(__file__).resolve().parent
OLD=ROOT/'resources/verification/reference3-runtime-qualified-20261030'
OUT=ROOT/'resources/verification/ows-exceptions-qualified-20261030'
read=lambda p:json.loads(p.read_text(encoding='utf-8-sig'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
rel=lambda p:p.relative_to(ROOT).as_posix()
def write(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')

def main():
    assert not OUT.exists(), 'Inspect existing qualification checkpoint instead of overwriting'
    final=read(RAW/'final-results.json');matrix=read(RAW/'native-final-results.json');http=read(RAW/'http-final-results.json');browser=read(RAW/'admin-browser-results.json')
    binary=ROOT/'artifacts/build/ows-exceptions-20261030/final/tastegeo-server.exe';native=sha(binary)
    assert len(final['cases'])==168 and final['different']==0
    assert matrix['pass'] and http['pass'] and browser['pass']
    assert {final['exeSha256'],matrix['binarySha256'],http['nativeSha256'],browser['nativeSha256']}=={native}
    assert read(RAW/'gates-final.json')['selectedRuntimeGatesPassed']
    preservation=read(RAW/'preservation-before.json');assert all(sha(ROOT/p)==h for p,h in preservation.items())
    OUT.mkdir()
    names=['reference-results.json','reference-responses.zip','reference-probes.json','reference-probes.zip','reference-updates.json','reference-updates.zip','reference-normalized.json','reference-extra.json','reference-extra.zip','reference-reuse-audit.json','reuse-before.json','preservation-before.json','gates-final.json','final-results.json','native-final-results.json','http-final-results.json','admin-browser-results.json','candidate-inputs.json']
    for p in RAW.iterdir():
        if p.is_file() and (p.name in names or p.suffix in ['.py','.mjs','.log'] or p.name.endswith('-shutdown.json')):shutil.copyfile(p,OUT/p.name)
    for n in ['core-equivalence.json','contract-source-binding.json','launcher-build.json']:shutil.copyfile(OLD/n,OUT/n)
    with zipfile.ZipFile(OUT/'native-final-responses.zip','w',zipfile.ZIP_DEFLATED) as z:
        for folder in ['final/responses','native-final/responses']:
            for p in (RAW/folder).rglob('*.bin'):z.write(p,p.relative_to(RAW).as_posix())
    for theme in ['light','dark']:shutil.copyfile(RAW/'browser-final'/('mode-'+theme+'.png'),OUT/('mode-'+theme+'.png'))
    scope=read(ROOT/'docs/compatibility/product-scope.json');reference={**scope['reference'],'binding':rel(OUT/'core-equivalence.json'),'bindingSha256':sha(OUT/'core-equivalence.json'),'runtimeRevision':'fbf8bbc9e2c82271c1129fc77effbb09b1f20ae3','qualification':'Stock3.x core input equivalence only; no extension/community promotion'}
    result={'status':'SCOPED_REFERENCE3_EXCEPTION_CONTRACT_DEV_VERIFIED','reference':reference,'baselineCommit':scope['candidateBaselineCommit'],'nativeSha256':native,'worktreeDirty':True,'reusedReferenceConditions':136,'newGetFormConditions':32,'totalConditions':168,'equal':168,'different':0,'previouslyEqualPreserved':125,'previousDifferencesFixed':11,'visibilityConditions':126,'visibilityLifecycle':6,'http':63,'injectedBrowser':3,'normalBrowser':11,'browserScope':'Actual Chromium controls on two isolated Native endpoints; actual GeoServer differential is separate HTTP.','debugServer':283,'debugIgnored':8,'relatedRelease':7,'wholeProductComplete':False,'next':'A-OWS-CONFIGURED-VERSIONS','packageInstallDeployCommit':False}
    write(OUT/'checkpoint.json',result)
    limitations=[
        'HTTP KVP fixed profiles only. Decisions compare status, Content-Type, XML root/namespace/version, exception code/locator; not exact message text, XML bytes, RGB or whole capabilities content.',
        '136 reference requests reuse verified3.x inputs/artifacts;32 GET/form requests freshly measured against that same qualified core runtime.2.27.1 historical results are not expectations.',
        'Configured/default/legacy version combinations, XML/query precedence and arbitrary exception matrices remain unqualified; OWS-001, phaseA and whole A-F are incomplete.',
        'No new generic resource authorization bypass. Early duplicate syntax errors remain error documents; recognized execution requests still authenticate and authorize before handlers.',
        'Actual Admin two-connection Chromium uses two Native endpoints. GeoServer stock runtime responses are independently compared by HTTP; this is not a two-product GUI rendering claim.',
        'Unchanged Admin375/last16/lint/production/auth-onlyHTTP11 and unchanged Rust components reuse input/output hash proof. Current Native-related HTTP, modes and browser checks are fresh on one candidate.',
        'Workspace rustfmt remains failed on unchanged catalog_visibility.rs; changed3files pass scoped formatting. Strict i18n188/185 and standalone tracing warning remain open.',
        'Original WAR/runtime revision, active source43aad8a, operational data, samples242, drafts, recovery keys and historical evidence are preserved. No package/install/deploy/QA/version/tag/commit.'
    ]
    body=f'''## GeoServer3 공통 예외 계약 — 2026-10-30

**SCOPED_REFERENCE3_EXCEPTION_CONTRACT_DEV_VERIFIED · A-OWS-EXCEPTION-CONTRACT · 3.1.0-SNAPSHOT/43aad8a · Native {native[:12]}**. 서비스 선택 전 SERVICE·REQUEST·VERSION·WMTVER 중복은 HTTP200/OWS1.0/소문자 locator로 반환합니다. WFS2의 ACCEPTVERSIONS·UPDATESEQUENCE 중복은 서비스 읽기 단계의 HTTP400/OWS1.1 보고서2.0/대문자 locator로 구분합니다. WMS1.3·WFS2·WCS2·WMTS의 REQUEST 누락과 알 수 없는 작업에 대한 상태·Content-Type·네임스페이스·보고서 버전·locator를 실제3.x 계약에 맞췄습니다. WCS2 알 수 없는 작업은501이며 실행 권한 확인 뒤 진단합니다.

기존3.x136조건의125성공을 보존하고11차이를 해소했습니다. 동일한 검증된 런타임 입력·JAR297·컨테이너·호스트 클래스 해시를 확인해 기존 응답을 재사용했고, 추가 GET/폼 POST32조건을 새 격리 GeoServer에서 측정했습니다. 최종 단일 Native에서 **168/168일치**, 공개 모드126/수명주기6, Admin HTTP63·응답 주입 브라우저3·일반 브라우저11 및 익명 실행 차단을 확인했습니다. 비교는 HTTP/Content-Type/XML 루트·버전/예외 code·locator이며 메시지 원문·전체 XML·RGB 동등성 합격이 아닙니다. 일반 브라우저는 두 Native 연결을 사용했고 GeoServer 비교는 별도 HTTP입니다.

전체 Server Debug283/제외8·전체 workspace Clippy와 마지막 Server Clippy·Release 빌드·관련 Release7을 검증했습니다. 변경 없는 다른 Rust 구성 요소와 Admin375/마지막16/lint/build/순수HTTP11은 입력·산출물 해시로 재사용했습니다. 중간 테스트의 이전 기대값·잘못된 WMTS 테스트 경로·실행 중 테스트 EXE 링크 잠금 실패를 보존하고 수정/종료 후 해당 게이트부터 재개했습니다. 전체 rustfmt의 기존 catalog_visibility.rs 실패는 남아 있으며 변경3파일 검사만 통과했습니다. strict i18n188/185·standalone 추적 경고도 미해결입니다.

다음은 **A-OWS-CONFIGURED-VERSIONS**입니다. 구성·기본/구버전 조합·XML 협상 및 나머지 예외 프로필을 실제3.x 기준으로 검토해야 합니다. OWS-001·A단계·A~F·제품 전체는 미완료입니다. 기존 변경·샘플242·원본 WAR·과거 근거·운영 데이터·초안·복구 키를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/ows-exceptions-qualified-20261030`. 아래 내용은 당시 후보의 역사적 기록입니다.
'''
    for n in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','apps/admin/IMPLEMENTATION_STATUS.md','docs/PRODUCT_COMPLETION_PLAN.md']:
        p=ROOT/n;s=p.read_text(encoding='utf-8-sig');first,_,rest=s.partition('\n');p.write_text(first+'\n\n'+body+'\n'+rest.lstrip('\n'),encoding='utf-8')
    (OUT/'RESULT.ko.md').write_text('# GeoServer3 공통 예외 계약 수정\n\n'+body,encoding='utf-8')
    priorpath=OLD/'a-ows-version-negotiation-receipt.json';prior=read(priorpath)
    changed=[p for p,h in prior['inputs'].items() if sha(ROOT/p)!=h];assert set(changed)<={'crates/tastegeo-server/src/lib.rs','crates/tastegeo-server/src/capabilities_negotiation.rs','apps/admin/IMPLEMENTATION_STATUS.md'},changed
    assert all(sha(ROOT/p)==h for p,h in prior['outputs'].items())
    inputs={p:sha(ROOT/p) for p in prior['inputs']};inputs['crates/tastegeo-server/src/dispatch_exceptions.rs']=sha(ROOT/'crates/tastegeo-server/src/dispatch_exceptions.rs')
    outputs={**prior['outputs'],rel(binary):native,rel(binary.with_name('tastegeo_server.pdb')):sha(binary.with_name('tastegeo_server.pdb'))}
    for p in OUT.iterdir():
        if p.is_file() and p.name!='qualify.py':outputs[rel(p)]=sha(p)
    gates=prior['gates']
    for g in gates:
        if g['exit']==0:g['evidence']='gates-final.json; fresh Native-related HTTP/modes/browser, unchanged Admin gates hash-reused'
    for f in scope['findings']:
        if not f.get('receipt') and f['id']!='A-OWS-EXCEPTION-CONTRACT':continue
        record={'schemaVersion':1,'findingId':f['id'],'baseline':scope['candidateBaselineCommit'],'reference':reference,'inputs':inputs,'outputs':outputs,'gates':gates,'nativeSha256':native,'adminBuildId':http['adminBuildId'],'runtime':prior['runtime'],'runtimeSha256':prior['runtimeSha256'],'provenance':result,'scope':limitations,'reusedFrom':{'path':rel(priorpath),'sha256':sha(priorpath),'changedInputs':changed}}
        p=OUT/(f['id'].lower()+'-receipt.json');write(p,record);f.update(receipt=rel(p),status='implemented-scoped-dev-verified')
        if f['id']=='A-OWS-EXCEPTION-CONTRACT':f.update(summary='11 measured3.x common exception differences fixed;168 GET/form/profile decisions equal, authorization retained.',requiredGates=['ows-differential','ows-auth-http','native-debug','native-lint','native-release-build','native-related-release-tests','native-format-changed'])
    for a in scope['assessments']:
        original=ROOT/a['path'];d=read(original);d.update(reference=reference,historicalReview={'path':rel(original),'sha256':sha(original)},verification=result,limitations=limitations)
        if a['id']=='ASSESS-OWS-001':
            a['findingIds']+=['A-OWS-EXCEPTION-CONTRACT'];a['remainingFindings']=['A-OWS-CONFIGURED-VERSIONS'];d.update(findingIds=a['findingIds'],remainingFindings=a['remainingFindings'])
            for c in d.get('contracts',[]):
                if c['id']=='OWS-EXCEPTION-ADAPTER':c.update(status='implemented-measured3-http-profiles-dev-verified',cases=[x['case'] for x in final['cases'] if x['case'] in read(OLD/'checkpoint.json')['remainingExceptionCases']])
        p=OUT/(a['id'].lower()+'-review.json');write(p,d);a.update(path=rel(p),sha256=sha(p))
    scope['reference']['provenance']=rel(OUT/'core-equivalence.json');write(ROOT/'docs/compatibility/product-scope.json',scope)
    for n,entry in [('.gitignore','\n# GeoServer3 scoped common exceptions evidence; private runtime stays ignored.\n!/resources/verification/ows-exceptions-qualified-20261030/\n!/resources/verification/ows-exceptions-qualified-20261030/**\n/resources/verification/ows-exceptions-qualified-20261030/*/\n'),('.gitattributes','\nresources/verification/ows-exceptions-qualified-20261030/** -text whitespace=blank-at-eol,blank-at-eof,space-before-tab,cr-at-eol\n')]:
        p=ROOT/n;s=p.read_text();p.write_text(s.rstrip()+'\n'+entry)
    p=ROOT.parents[2]/'agents/dev-01/TASKS.md';s=p.read_text(encoding='utf-8-sig');p.write_text(s.rstrip()+'\n\n## TASTEGEO3 공통 예외 계약 — 2026-10-30\n\n- '+result['status']+'. 기존125성공 보존·11차이 수정, 새GET/폼32 포함168/168. 단일Native에서 공개126/수명주기6·HTTP63·브라우저14. Server Debug283/제외8·Clippy·Release/관련7; 전체fmt 기존실패 유지. 다음 A-OWS-CONFIGURED-VERSIONS, OWS/A~F 전체미완료. 정본 sources/v1.0/tastedev-geo/resources/verification/ows-exceptions-qualified-20261030. 기존변경·운영데이터·근거 보존; 패키지·설치·배포·커푸 없음.\n',encoding='utf-8')
    print(json.dumps(result,ensure_ascii=False))

if __name__=='__main__':main()
