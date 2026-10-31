"""Correct the active source baseline; do not relabel historical comparisons."""
from pathlib import Path
import hashlib,io,json,subprocess,zipfile,xml.etree.ElementTree as ET
ROOT=Path.cwd();RAW=ROOT/'resources/verification/reference3-alignment-20261030';OUT=ROOT/'resources/verification/reference3-alignment-qualified-20261030'
OLD=ROOT/'resources/verification/ows-common-qualified-20261030'
SOURCE=Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver')
COMMIT='43aad8a81dec0d5376ad58f7929b3cac60a7dbbb';VERSION='3.1.0-SNAPSHOT'
def read(p):return json.loads(p.read_text(encoding='utf-8-sig'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(ROOT).as_posix()
def write(p,v):p.write_bytes((json.dumps(v,ensure_ascii=False,indent=2)+'\n').encode())
def main():
    OUT.mkdir(exist_ok=True)
    assert subprocess.check_output(['git','-C',str(SOURCE),'rev-parse','HEAD'],text=True).strip()==COMMIT
    target=None
    for line in (SOURCE.parents[1]/'.env').read_text(encoding='utf-8-sig').splitlines():
        if '=' in line and line.split('=',1)[0].strip()=='TARGET_VERSION':target=line.split('=',1)[1].strip().strip(chr(34)).strip(chr(39))
    assert target==VERSION
    binding={'schemaVersion':1,'sourceVersion':VERSION,'sourceCommit':COMMIT,'originalProjectTargetVersion':target,'sourceFiles':{},'referenceRuntime':'matching-commit-runtime-pending'}
    for name in ['src/pom.xml','src/ows/src/main/java/org/geoserver/ows/Dispatcher.java','src/ows/src/main/java/org/geoserver/ows/util/RequestUtils.java','src/wcs2_0/src/main/java/org/geoserver/wcs2_0/util/RequestUtils.java']:
        b=subprocess.check_output(['git','-C',str(SOURCE),'show',COMMIT+':'+name])
        current=(SOURCE/name).read_bytes().replace(b'\r\n',b'\n')
        assert current==b,('Modified source needs explicit separate binding',name)
        if name=='src/pom.xml':assert ET.fromstring(b).find('{*}version').text==VERSION
        binding['sourceFiles'][name]=hashlib.sha256(b).hexdigest()
    war=SOURCE/'src/web/app/target/geoserver.war';candidate={'path':str(war),'sha256':sha(war),'eligibleForActiveReference':False,'reason':'Version matches but embedded Git commit differs from active source'}
    with zipfile.ZipFile(war) as w:
        jar=next(n for n in w.namelist() if n.startswith('WEB-INF/lib/gs-main-'))
        with zipfile.ZipFile(io.BytesIO(w.read(jar))) as j:
            manifest=j.read('META-INF/MANIFEST.MF').decode('utf-8',errors='replace')
            fields=dict(line.split(': ',1) for line in manifest.splitlines() if ': ' in line)
            candidate.update(version=fields.get('Project-Version'),gitCommit=fields.get('Git-Revision'),jdkSpec=fields.get('Build-Jdk-Spec'))
    assert candidate['version']==VERSION and candidate['gitCommit']!=COMMIT
    binding['existingWarCandidate']=candidate
    write(OUT/'source-binding.json',binding)
    preserved={}
    for name in ['catalog-visibility-qualified-20261030','request-resource-bounds-qualified-20261030','response-resource-bounds-qualified-20261030','ows-common-qualified-20261030']:
        for p in (ROOT/'resources/verification'/name).iterdir():
            if p.is_file():preserved[rel(p)]=sha(p)
    write(OUT/'historical-preservation.json',preserved)
    scopepath=ROOT/'docs/compatibility/product-scope.json';scope=read(scopepath)
    legacy=read(OLD/'contract-review.json')['reference']
    assert legacy['version']=='2.27.1'
    scope['reference']={'version':VERSION,'commit':COMMIT,'provenance':rel(OUT/'source-binding.json')}
    scope['legacyReferences']=[{'version':legacy['version'],'commit':legacy['commit'],'status':'historical-comparison-only','provenance':rel(OLD/'contract-review.json')}]
    prerequisite='A-REFERENCE3-REVALIDATION';scope['referencePrerequisite']=prerequisite
    for f in scope['findings']:
        if f['id'] in ['A-OWS-VERSION-NEGOTIATION','A-OWS-EXCEPTION-CONTRACT']:
            f['historicalSummary']=f.get('historicalSummary',f['summary']);f['historicalReference']=legacy
            f['status']='needs-reference-reassessment'
            f['summary']='Re-establish '+VERSION+' source/runtime behavior before treating historical2.27.1 differences as current defects: '+f['id']
            f['acceptance']=['Use the active3.x source commit and a matching isolated runtime to capture the public contract.','Preserve2.27.1 captures as historical controls; do not adopt their expected outputs without3.x comparison.','Verify current inputs/artifacts, authorization and recovery behavior on one candidate.']
    scope['findings']=[f for f in scope['findings'] if f['id']!=prerequisite]+[{'id':prerequisite,'stage':'A','risk':0,'features':['CAT-001','SEC-001','OWS-001'],'dependsOn':[],'status':'source-aligned-runtime-pending','summary':'Active source is GeoServer3.1.0-SNAPSHOT/43aad8a. Obtain a matching isolated runtime and requalify contracts;2.27.1 comparisons do not attest3.x. Existing3.1 WAR embeds a different commit.','paths':['docs/compatibility/product-scope.json','tools/product_roadmap.py'],'acceptance':['Bind active3.x POM, source commit, original TARGET_VERSION and runtime artifact provenance.','Reject same-version/different-commit and cross-major evidence promotion.','Run CAT/SEC/OWS contract comparisons against a matching isolated3.x runtime before resuming compatibility changes.']}]
    body='''## GeoServer 3.x reference correction — 2026-10-30

**REFERENCE_SOURCE_ALIGNED_RUNTIME_REVALIDATION_PENDING · active GeoServer3.1.0-SNAPSHOT / 43aad8a81dec0d5376ad58f7929b3cac60a7dbbb**. 사용자 정정과 원본 프로젝트 TARGET_VERSION, 현재 src/pom.xml 및 Git blob을 대조했습니다. TASTEGEO는 GeoServer3.x 기반입니다. 앞서2.27.1/c7e6e87을 제품의 현재 호환 기준으로 고정한 판단을 정정합니다. 현재 소스 기준은3.1.0-SNAPSHOT/43aad8a이며 원본 checkout은 변경하지 않았습니다.

기존2.27.1 비교의60조건40일치·버전9/예외11 차이와251/48/29 등의 과거 성공 수치는 당시 비교 기록으로 보존합니다. 이 숫자들을3.x 성공 또는 현재 결함 수로 사용하지 않습니다. Native 구현·단위/컴파일·Admin 동작 근거와 특정 GeoServer 버전의 동등성 근거를 분리합니다. 기존 구현은 되돌리지 않으며3.x 계약에 맞는지 다시 확인해야 합니다.

로드맵 생성기는 review의 참조 버전과 커밋까지 활성 기준과 대조하도록 수정했습니다. 로컬 개발 게이트가 유효하더라도 참조가 다르면 **reference_revalidation_required**이며 현재3.x 호환성 합격이 아닙니다. 같은 SNAPSHOT 버전명에 다른 커밋도 통과시키지 않습니다. 기존 CAT/SEC/OWS 검토는3.x 재검증 대상입니다.

기존 원본 경로의 WAR는3.1.0-SNAPSHOT이지만 내장 Git-Revision은fbf8bbc9e2c82271c1129fc77effbb09b1f20ae3입니다. 활성43aad8a와 달라 matching reference로 채택하지 않았습니다. 실제3.x 동등성 검증은 아직 실행하지 않았습니다. 다음 선행 작업은 **A-REFERENCE3-REVALIDATION**: 소스 커밋에 맞는 격리3.x 런타임을 결합하고 CAT/SEC/OWS의 실제 응답을 재확보한 뒤 버전 협상·예외 수정을 재개합니다.

이번 정정은 도구·문서·근거 메타데이터 변경입니다. 제품 Native/Admin 코드·실행 파일·샘플·운영 데이터·기존 검증 원본을 변경하지 않았고 Rust/Admin 재컴파일·패키지 생성·설치·운영 배포·버전/태그·커푸는0입니다. 사용자용 동작 변경이 없어 docs/releases/next.md에 내부 기준 정정 항목을 추가하지 않았습니다. 전체 A~F 및 제품 완료는 미완료입니다.

정본: `resources/verification/reference3-alignment-qualified-20261030/source-binding.json`, `RESULT.ko.md`, `checkpoint.json`. 아래는 당시 기준의 역사적 기록입니다.
'''
    for name in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','apps/admin/IMPLEMENTATION_STATUS.md','docs/PRODUCT_COMPLETION_PLAN.md']:
        p=ROOT/name;s=p.read_text(encoding='utf-8-sig')
        if body.splitlines()[0] not in s:
            first,_,rest=s.partition('\n');p.write_bytes((first+'\n\n'+body+'\n'+rest.lstrip('\n')).encode())
    (OUT/'RESULT.ko.md').write_bytes(('# GeoServer3.x 활성 기준 정정\n\n'+body).rstrip().encode()+b'\n')
    # Rebind metadata-only changes for local gates; preserve their original comparison reference.
    for f in scope['findings']:
        if not f.get('receipt'):continue
        original=ROOT/f['receipt']
        if original.parent==OUT:original=OLD/original.name.removeprefix('local-')
        record=read(original);oldinputs=record['inputs'];outputs=record['outputs']
        changed=[n for n,v in oldinputs.items() if sha(ROOT/n)!=v]
        assert set(changed)<={'apps/admin/IMPLEMENTATION_STATUS.md'},changed
        assert all(sha(ROOT/n)==v for n,v in outputs.items())
        record.update(inputs={n:sha(ROOT/n) for n in oldinputs},reference=legacy,activeReference=scope['reference'],verificationScope='Local development gates only; current3.x equivalence is not attested',reusedFrom={'path':rel(original),'sha256':sha(original),'changedInputs':changed,'reason':'Only an uncompiled status document changed; all runtime/compiler inputs and outputs hash-match'})
        name='local-'+original.name
        write(OUT/name,record);f['receipt']=rel(OUT/name)
    write(scopepath,scope)
    write(OUT/'checkpoint.json',{'status':'REFERENCE_SOURCE_ALIGNED_RUNTIME_REVALIDATION_PENDING','reference':scope['reference'],'historicalReference':legacy,'runtimeCandidateEligible':False,'next':prerequisite,'wholeProductComplete':False,'productCodeChanged':False,'productRecompiled':False,'packageInstallationDeployment':False})
    for name,line in [('.gitignore','\n# Reference3 source alignment and conservative evidence binding.\n!/resources/verification/reference3-alignment-qualified-20261030/\n!/resources/verification/reference3-alignment-qualified-20261030/**\n/resources/verification/reference3-alignment-qualified-20261030/*/\n'),('.gitattributes','\nresources/verification/reference3-alignment-qualified-20261030/** -text whitespace=blank-at-eol,blank-at-eof,space-before-tab,cr-at-eol\n')]:
        p=ROOT/name;s=p.read_text(encoding='utf-8')
        if 'reference3-alignment-qualified-20261030/' not in s:p.write_bytes((s.rstrip()+'\n'+line).encode())
    p=ROOT.parents[2]/'agents/dev-01/TASKS.md';s=p.read_text(encoding='utf-8-sig')
    entry='''
## TASTEGEO GeoServer3.x 기준 정정 — 2026-10-30

- 원본 TARGET_VERSION/POM3.1.0-SNAPSHOT·현재43aad8a 확인. 이전2.27.1/c7e6e87 판정은 역사적 비교로 보존하며3.x 합격/결함 수로 사용하지 않는다. 버전뿐 아니라 커밋까지 review binding 검사, CAT/SEC/OWS 재검증 필요 표시.
- 기존3.1 WAR Git-Revision fbf8bbc9가 현재43aad8a와 달라 재사용 보류. 다음 A-REFERENCE3-REVALIDATION에서 matching 격리 런타임·공통 계약 재확보 후 OWS 버전/예외 작업 재개. 제품 코드·산출물·데이터·이전 정본 보존, 앱 재컴파일/패키지/설치/배포/커푸0.
- 정본 sources/v1.0/tastedev-geo/resources/verification/reference3-alignment-qualified-20261030.
'''
    if entry.splitlines()[1] not in s:p.write_bytes((s.rstrip()+'\n'+entry).encode())
    assert all(sha(ROOT/n)==v for n,v in preserved.items())
    print(json.dumps({'reference':scope['reference'],'historicalFilesPreserved':len(preserved),'runtimeCandidateEligible':False,'productCodeChanged':False}))
if __name__=='__main__':main()
