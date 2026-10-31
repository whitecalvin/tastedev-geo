"""Qualify only the measured stock GeoServer3 contracts; preserve historical receipts."""
from pathlib import Path
import hashlib,json,re,shutil,zipfile

ROOT=Path(__file__).resolve().parents[3]
RAW=Path(__file__).resolve().parent
OUT=ROOT/'resources/verification/reference3-runtime-qualified-20261030'
OLD=ROOT/'resources/verification/reference3-alignment-qualified-20261030'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
read=lambda p:json.loads(p.read_text(encoding='utf-8-sig'))
rel=lambda p:p.relative_to(ROOT).as_posix()
def write(p,value):p.write_text(json.dumps(value,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')

def main():
    assert not OUT.exists(), 'Do not overwrite an existing qualification; inspect its checkpoint first'
    final=read(RAW/'final-r2-results.json')
    matrix=read(RAW/'native-final-results.json')
    http=read(RAW/'http-final-results.json')
    browser=read(RAW/'admin-browser-results.json')
    assert final['different']==11 and len(final['cases'])==136
    assert matrix['pass'] and http['pass'] and browser['pass']
    binary=ROOT/'artifacts/build/reference3-runtime-20261030/final-r2/tastegeo-server.exe'
    native=sha(binary)
    assert {final['exeSha256'],matrix['binarySha256'],http['nativeSha256'],browser['nativeSha256']}=={native}
    assert read(RAW/'gates-final.json')['selectedRuntimeGatesPassed']
    OUT.mkdir(exist_ok=True)
    allowed=['core-equivalence.json','contract-source-binding.json','prior-input-output-audit.json','candidate-inputs.json','preservation-before.json','reference-results.json','reference-responses.zip','reference-modes.json','reference-modes.zip','reference-normalized.json','reference-probes.json','reference-probes.zip','reference-updates.json','reference-updates.zip','version.json','launcher-build.json','launcher-build.log','gates-final.json','final-r2-results.json','native-final-results.json','http-final-results.json','admin-browser-results.json']
    for p in RAW.iterdir():
        if p.is_file() and (p.name in allowed or p.suffix in ['.py','.mjs','.java','.log'] or p.name.endswith('-shutdown.json') or p.name=='shutdown.json'):
            shutil.copyfile(p,OUT/p.name)
    with zipfile.ZipFile(OUT/'native-final-responses.zip','w',zipfile.ZIP_DEFLATED) as z:
        for folder in ['final-r2/responses','native-final/responses']:
            for p in (RAW/folder).rglob('*.bin'):z.write(p,p.relative_to(RAW).as_posix())
    for theme in ['light','dark']:
        shutil.copyfile(RAW/'browser-final'/('mode-'+theme+'.png'),OUT/('mode-'+theme+'.png'))
    scope=read(ROOT/'docs/compatibility/product-scope.json')
    reference={**scope['reference'],'binding':rel(OUT/'core-equivalence.json'),'bindingSha256':sha(OUT/'core-equivalence.json'),'runtimeRevision':'fbf8bbc9e2c82271c1129fc77effbb09b1f20ae3','qualification':'Scoped core input equivalence, not commit identity or extension/community qualification'}
    remaining=[c['case'] for c in final['cases'] if not c['equal']]
    result={'status':'REFERENCE3_CORE_REQUALIFIED_VERSION_PROFILE_DEV_VERIFIED','reference':reference,'nativeSha256':native,'sourceBaseline':scope['candidateBaselineCommit'],'worktreeDirty':True,'conditions':136,'equal':125,'different':11,'fixedOfOriginal118':42,'remainingExceptionCases':remaining,'visibilityConditions':len(matrix['cases']),'visibilityLifecycle':len(matrix['extra']),'httpCases':sum(not c.startswith('browser-') for c in http['cases']),'injectedBrowserCases':sum(c.startswith('browser-') for c in http['cases']),'browserCases':len(browser['cases']),'browserSource':'Actual Chromium; two Native endpoints exercise Admin connection controls. GeoServer differential is separate HTTP capture.','wholeProductComplete':False,'next':'A-OWS-EXCEPTION-CONTRACT','packageInstallDeployCommit':False}
    write(OUT/'checkpoint.json',result)
    text=f'''## GeoServer 3.x コア再検証・버전 협상 — 2026-10-30

**REFERENCE3_CORE_REQUALIFIED_VERSION_PROFILE_DEV_VERIFIED · 기준3.1.0-SNAPSHOT/43aad8a · Native {native[:12]}**. 원본 WAR의 내장 커밋fbf8bbc9는 보존했습니다. 현재43aad8a와의 전체 변경8개 및 루트 의존성 변경을 대조하고, 변경된 모듈·의존성이 WAR에 없으며 코어 입력이 같음을 확인한 범위에서만 재사용합니다. extension/community 및 전체 제품 동등성은 판정하지 않습니다.

실제3.x 응답으로 HTTP KVP GetCapabilities의 VERSION·ACCEPTVERSIONS·WMTVER 선택, WFS 두 단계 협상, WMTS 게이트웨이 동작, WCS2 갱신 순서(같으면 빈 Capabilities, 미래·잘못된 값은 오류)를 구현했습니다. XML·데이터 요청의 기존 읽기 경로와 명시적으로 활성화한 Native WFS2.0.2 확장은 보존했습니다.

기존118조건은65일치/53차이에서107일치/11차이로 개선했고, 새 판별18조건을 포함한136조건은125일치/11차이입니다. 비교는 HTTP·Content-Type·XML 루트/버전·예외 코드/locator 및 갱신 순서의 빈 결과 여부입니다. 전체 Capabilities 리소스·RGB·데이터 값·설정별 버전 목록·XML 협상·공식 적합성 합격이 아닙니다. 카탈로그 공개 모드126조건·수명주기6, 실제 Admin HTTP와 Chromium 검증은 동일한 최종 Native 후보에 결합했습니다.

현재 서버 Debug280건과 마지막 MIME 경계1건, 전체 Clippy·Release 빌드 및 관련 Release 테스트를 검증했습니다. 변경 없는 타 crate와 Admin375/마지막16/lint/build/순수HTTP11은 입력·산출물 해시 확인 후 유효 범위에서 재사용했습니다. 샌드박스 파일 교체/소켓 거부 실패와 실패한 중간 후보는 보존했습니다. 전체 rustfmt의 기존 catalog_visibility.rs 실패는 보존하며 변경 파일 검사만 통과했습니다.

다음은 **A-OWS-EXCEPTION-CONTRACT**의 실제3.x 예외11차이입니다. 구성별 서비스 버전·XML 협상은 별도 미검증 계약이며 기본 프로필 검증으로 완료 처리하지 않습니다. 기존2.27.1 수치는 역사적 비교로만 보존합니다. A~F 및 제품 전체는 미완료입니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다.

정본: `resources/verification/reference3-runtime-qualified-20261030`. 아래 내용은 당시 기준의 역사적 기록입니다.
'''
    text=text.replace('コア再検証','코어 재검증')
    for name in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','apps/admin/IMPLEMENTATION_STATUS.md','docs/PRODUCT_COMPLETION_PLAN.md']:
        p=ROOT/name;s=p.read_text(encoding='utf-8-sig');first,_,rest=s.partition('\n')
        if text.splitlines()[0] not in s:p.write_text(first+'\n\n'+text+'\n'+rest.lstrip('\n'),encoding='utf-8')
    (OUT/'RESULT.ko.md').write_text('# GeoServer3 코어 재검증과 버전 협상\n\n'+text,encoding='utf-8')
    # Only source/compiled runtime boundaries may be rebound; never promote old reference responses.
    prior=read(OLD/'local-ows-service-receipt.json')
    changed=[n for n,h in prior['inputs'].items() if sha(ROOT/n)!=h]
    assert set(changed)<={'crates/tastegeo-server/src/lib.rs','apps/admin/IMPLEMENTATION_STATUS.md'},changed
    assert all(sha(ROOT/n)==h for n,h in prior['outputs'].items())
    inputs={n:sha(ROOT/n) for n in prior['inputs']}
    inputs['crates/tastegeo-server/src/capabilities_negotiation.rs']=sha(ROOT/'crates/tastegeo-server/src/capabilities_negotiation.rs')
    outputs={**prior['outputs'],rel(binary):native,rel(binary.with_name('tastegeo_server.pdb')):sha(binary.with_name('tastegeo_server.pdb'))}
    for p in OUT.iterdir():
        if p.is_file() and p.name not in ['qualify.py']:outputs[rel(p)]=sha(p)
    gates=prior['gates']
    for g in gates:
        if g['name'] in ['admin-tests','admin-lint','admin-production-build']:g['reuse']='Unchanged compiled Admin inputs and all standalone outputs hash-match prior receipt'
        elif g['exit']==0:g['evidence']='Fresh final candidate native-final/http-final/admin-browser/final-r2; see gates-final.json'
    for finding in scope['findings']:
        fid=finding['id']
        if finding.get('receipt') or fid in ['A-REFERENCE3-REVALIDATION','A-OWS-VERSION-NEGOTIATION']:
            record={'schemaVersion':1,'findingId':fid,'baseline':scope['candidateBaselineCommit'],'reference':reference,'inputs':inputs,'outputs':outputs,'gates':gates,'nativeSha256':native,'adminBuildId':http['adminBuildId'],'runtime':prior['runtime'],'runtimeSha256':prior['runtimeSha256'],'scope':'Measured stock3 HTTP contracts only; original captures and metadata remain historical','provenance':result,'unchangedLocalGatesFrom':{'path':rel(OLD/'local-ows-service-receipt.json'),'sha256':sha(OLD/'local-ows-service-receipt.json')}}
            path=OUT/(fid.lower()+'-receipt.json');write(path,record);finding['receipt']=rel(path);finding['status']='implemented-scoped-dev-verified'
        if fid=='A-REFERENCE3-REVALIDATION':finding['summary']='Active3.x core inputs scoped-equivalent to unchanged WAR; fresh CAT/SEC/OWS HTTP and current Native/Admin gates bound. Extensions remain unqualified.'
        if fid=='A-OWS-VERSION-NEGOTIATION':finding['summary']='Stock3.x HTTP KVP capabilities version selection and WCS update sequence implemented; configured versions and XML negotiation remain separate.'
        if fid=='A-OWS-EXCEPTION-CONTRACT':
            finding.update(status='confirmed-gap',summary='11 freshly measured3.x missing/unknown/duplicate request exception envelope/status/Content-Type/locator differences.',acceptance=['Fix the11 cases in final-r2-results.json against actual3.x responses; preserve valid/error authorization boundaries.','Revalidate the final Native candidate and preserve existing successful contracts.'])
    scope['findings'].append({'id':'A-OWS-CONFIGURED-VERSIONS','stage':'A','risk':4,'features':['OWS-001'],'dependsOn':['A-OWS-VERSION-NEGOTIATION'],'status':'needs-analysis','summary':'Assess ServiceInfo versions configuration and XML GetCapabilities negotiation; Native runtime settings lack a version-list field. No configured-profile equivalence claim.','paths':['crates/tastegeo-server/src/capabilities_negotiation.rs','crates/tastegeo-server/src/lib.rs'],'acceptance':['Measure3.x configured-version and XML negotiation behavior before choosing an implementation.','Include persistence, REST/Admin configuration, restart and rollback as required by the measured contract.']})
    for item in scope['assessments']:
        oldpath=ROOT/item['path'];oldrecord=read(oldpath)
        record={'schemaVersion':1,'assessmentId':item['id'],'status':'reviewed_partial_bound','reference':reference,'historicalReview':{'path':rel(oldpath),'sha256':sha(oldpath)},'findingIds':item['findingIds'],'remainingFindings':item['remainingFindings'],'verification':result,'limitations':['Only measured stock HTTP contracts; extension/community, configured versions, XML and whole-product equivalence pending.','Existing rustfmt baseline, strict i18n188/185 and standalone tracing warning remain open.']}
        if item['id']=='ASSESS-OWS-001':
            item['findingIds']+=['A-REFERENCE3-REVALIDATION','A-OWS-VERSION-NEGOTIATION'];item['remainingFindings']=['A-OWS-EXCEPTION-CONTRACT','A-OWS-CONFIGURED-VERSIONS'];record.update(findingIds=item['findingIds'],remainingFindings=item['remainingFindings'],contracts=oldrecord.get('contracts',[]))
            for c in record['contracts']:
                if c['id']=='OWS-VERSION-PRECEDENCE':c.update(status='implemented-stock3-http-profile-dev-verified',cases=[x['case'] for x in final['cases'] if x['equal']])
                if c['id']=='OWS-EXCEPTION-ADAPTER':c['cases']=remaining
        path=OUT/(item['id'].lower()+'-review.json');write(path,record);item.update(path=rel(path),sha256=sha(path))
    scope['reference']['provenance']=rel(OUT/'core-equivalence.json');write(ROOT/'docs/compatibility/product-scope.json',scope)
    for name,entry in [('.gitignore','\n# Scoped GeoServer3 core runtime and contract requalification.\n!/resources/verification/reference3-runtime-qualified-20261030/\n!/resources/verification/reference3-runtime-qualified-20261030/**\n/resources/verification/reference3-runtime-qualified-20261030/*/\n'),('.gitattributes','\nresources/verification/reference3-runtime-qualified-20261030/** -text whitespace=blank-at-eol,blank-at-eof,space-before-tab,cr-at-eol\n')]:
        p=ROOT/name;s=p.read_text()
        if 'reference3-runtime-qualified-20261030/' not in s:p.write_text(s.rstrip()+'\n'+entry)
    p=ROOT.parents[2]/'agents/dev-01/TASKS.md';s=p.read_text(encoding='utf-8-sig');p.write_text(s.rstrip()+'\n\n## TASTEGEO3 코어 재검증·버전 협상 — 2026-10-30\n\n- '+result['status']+'. 기준3.1.0-SNAPSHOT/43aad8a, WARfbf8bbc9 코어 입력 동등성 범위 재사용. 최종136조건125일치/11예외 차이, 모드126/수명주기6·Native/Admin 실제 검증 결합. 다음 A-OWS-EXCEPTION-CONTRACT, 구성별 버전/XML·확장·전체 A~F 미완료. 정본 sources/v1.0/tastedev-geo/resources/verification/reference3-runtime-qualified-20261030. 기존 변경·데이터·근거 보존; 패키지·설치·배포·커푸 없음.\n',encoding='utf-8')
    print(json.dumps(result,ensure_ascii=False))

if __name__=='__main__':main()
