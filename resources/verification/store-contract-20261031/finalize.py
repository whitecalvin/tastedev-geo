from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;O=R/'resources/verification/connection-delete-qualified-20261031'
def read(p):return json.loads(p.read_text(encoding='utf-8-sig'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(R).as_posix()
def write(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
g=read(E/'gates-final.json');by={x['name']:x for x in g};assert all(by[n]['exit']==0 for n in ['debug-unicode-resume','debug-isolated_discovery','debug-isolated_edit','debug-fixture','release-lib','release-isolated_discovery','release-isolated_edit','release-fixture','clippy','format','release-build-resume'])
def passed(n):return sum(int(x) for x in re.findall(r'test result: ok\. (\d+) passed', (E/n).read_text(encoding='utf-8')))
assert '32 passed; 1 failed' in (E/'debug.log').read_text();assert passed('debug-unicode-resume.log')==1
assert sum(passed(n) for n in ['debug-unicode-resume.log','debug-isolated_discovery.log','debug-isolated_edit.log','debug-fixture.log'])+32==42
assert sum(passed(n) for n in ['release-lib.log','release-isolated_discovery.log','release-isolated_edit.log','release-fixture.log'])==42
a=read(E/'artifact.json');assert sha(R/a['path'])==a['sha256'] and all(sha(R/n)==h for n,h in a['source'].items())
n=read(E/'native-results.json');ref=read(E/'reference-results.json');assert n['pass'] and len(n['cases'])==7 and ref['pass'] and len(ref['cases'])==17
assert all(x.get('equal',True) for x in n['cases']) and read(E/'shutdown.json')['ownedPostgisStopped']
admin=read(E/'admin-reuse.json');assert all(sha(R/p)==h for p,h in {**admin['inputs'],**admin['outputs']}.items())
old=read(O/'candidate-binding.json');preservation={rel(p):sha(p) for p in O.iterdir() if p.is_file()}
write(E/'preservation.json',{'priorCanonicalFiles':preservation,'priorNativeSha256':admin['priorNativeRetainedSha256'],'scope':'Historical canonical files and old Native retained. Admin631 inputs/3869 outputs unchanged and reused. Old broad Native receipts remain source-bound to their old candidate; no silent rebind or whole-candidate claim.','runtimeFixtureRetention':'Owned private cluster/reference/native state retained for resume and the failed-case replay; no Cargo caches in verification. No package/install/deployment.'})
summary={'status':'SCOPED_POSTGIS_PRIMARY_KEY_DEV_VERIFIED','assessment':'ASSESS-STORE-001','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.31','contracts':15,'nativeSha256':a['sha256'],'debug':42,'release':42,'debugProfile':'C database32 successful library cases + failed Unicode case resumed alone on ICU und + discovery1/edit7/fixture1. C Unicode assertion failure remains preserved.','releaseProfile':'ICU library33 + C isolated discovery1/edit7/fixture1. Separate owned databases; not a universal collation claim.','clippy':True,'format':True,'releaseBuild':True,'referenceWfsRequests':13,'owsAliasDifference':1,'referenceSetup':4,'nativeReferenceEqualPairs':6,'nativeAnonymousDenied':1,'adminTestsReused':380,'adminBuildId':admin['adminBuildId'],'wholeNativeRequalification':False,'wholeProductComplete':False,'packageInstallDeployment':False}
write(E/'summary.json',summary)
review=read(E/'assess-store-001-review.json');review.update(status='reviewed_partial_bound',verification=summary);write(E/'assess-store-001-review.json',review)
scope=read(R/'docs/compatibility/product-scope.json');scope['candidateBaselineCommit']=summary['baselineCommit']
for x in scope['assessments']:
 if x['id']=='ASSESS-STORE-001':x['sha256']=sha(E/'assess-store-001-review.json')
write(R/'docs/compatibility/product-scope.json',scope)
section=f'''## PostGIS 공통 계약 대조·기본키 안전성 — 2026-10-31

**SCOPED_POSTGIS_PRIMARY_KEY_DEV_VERIFIED · ASSESS-STORE-001**. 기준 커밋 `{summary['baselineCommit'][:7]}`에서 STORE-001을15개 외부 계약으로 분해하고 Java ResourcePool·REST 두 Controller의 고정 객체와 GeoTools JDBC JAR 해시를 연결했습니다. 기준 GeoServer3.1.0-SNAPSHOT/43aad8a와 실행 WAR fbf8bbc9는 구분합니다. 전체 STORE-001/제품 완료가 아닙니다.

PostGIS 기본키 탐색이 INCLUDE payload 열을 복합키로 오인하던 문제와 자동 탐색이 복합키 일부를 피처 ID로 사용하던 문제를 수정했습니다. 실제 단일 기본키의 첫 키 열만 사용하며 복합키/키 없는 관계는 현재 프로파일에서 명시적으로 거부합니다. 최소권한 DB 역할에서 단일/카탈로그 조회, 값 변경 후 ID 유지,1행 수정·롤백과 거부를 검증했습니다. 영속 형식·운영 스키마·복구 키 변경은 없습니다.

PostGIS 구성 요소 Debug42·Release42·전체 해당 Clippy/Format·서버 개발 Release build를 확인했습니다. 초기 C 로캘의 Unicode 실패는 남기고 해당1건만 별도 ICU DB에서 재검증했습니다. Debug32건과 나머지 성공 게이트를 재실행하지 않았습니다. 정상 서버 빌드의 오래된 WFS 메타데이터로 발생한 E0425는 소스 바이트/캐시를 보존한 채 해당 의존성만 무효화해 빌드부터 재개했습니다. Native SHA256 `{a['sha256']}`입니다. GeoServer WFS1.0/1.1/2.0 조회13건 중 Native의 지원 INCLUDE 경로6쌍이 ID·속성·기하 일치하며 익명 요청1건을 거부했습니다. 앞선5쌍은 재사용하고 마지막 ID 조회는 양쪽에 표준 RESOURCEID를 보냈습니다. WFS2 FEATUREID 별칭은 기준200/Native400으로 원문을 보존하고 B-OWS-DATA-MEDIA-PROFILES에 남겼습니다. 복합키의 원본 동작6건도 미구현 경계로 보존합니다.

Admin631 입력·3869 산출물과 기존380검사의 로그 해시가 같아 재사용했습니다. 새 브라우저 인수는 수행하지 않았습니다. 기존17개 통합 receipt는 이전 후보에 고정된 역사 근거로 보존하며, 새 소스 전체의 합격으로 재연결하지 않습니다. 새 기본키 계약만 현재 후보로 증명합니다. 생성된 로드맵은 이 재검증 필요 상태를 표시합니다. 다음에는 기존 공통 계약의 새 Native 재검증 경계와 A-POSTGIS-CONNECTION-LIFECYCLE을 먼저 해결하고 STORE-003/002로 이어갑니다. 복합 FID·로캘·확장 타입/뷰·다중 DB 복구는 분리된 후속 항목입니다.

근거: resources/verification/store-contract-20261031/RESULT.ko.md 및 ASSESSMENT.ko.md. 격리 Server·GeoServer·PostGIS만 실행·종료했고 기존 변경·원본·운영 데이터·유효한 근거를 보존했습니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커밋/푸시는 수행하지 않았습니다.

'''
for name in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']:
 p=R/name;s=p.read_text(encoding='utf-8');head,_,rest=s.partition('\n');p.write_text(head+'\n\n'+section+rest.lstrip('\n'),encoding='utf-8')
(E/'RESULT.ko.md').write_text('# PostGIS 계약·기본키 탐색 구현 및 격리 검증\n\n'+section+'변경은 기본키 조회 두 문장과 문서/회귀 검사입니다. 소스 롤백에 데이터 마이그레이션이 필요하지 않으며 기존 실행 파일과 근거는 보존했습니다. PostgreSQL INCLUDE 의미는 [공식 pg_index 계약](https://www.postgresql.org/docs/current/catalog-pg-index.html)에 따릅니다.\n',encoding='utf-8')
raw=[p for p in E.iterdir() if p.is_file() and p.name not in {'finalize.py','finalize-run.log','checkpoint.json'}];hashes={p.name:sha(p) for p in raw}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
 for p in raw:z.write(p,p.name)
write(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'files':hashes,'scope':'Public top-level scripts/logs/results only; all private/runtime directories, DB files and native auth environment excluded.'})
normal={}
for p in raw:
 if p.suffix in {'.py','.json','.log','.md','.txt'}:
  text=p.read_text(encoding='utf-8-sig');text='\n'.join(re.sub(r'^ +\t','    ',x.rstrip(' \t')) for x in text.splitlines()).rstrip('\n')+'\n' if text.strip() else '';p.write_text(text,encoding='utf-8');normal[p.name]={'rawSha256':hashes[p.name],'reviewSha256':sha(p)}
write(E/'public-copy-normalization.json',normal)
# JSON serialization and indentation normalization preserve assessment bytes; bind the review copy.
scope=read(R/'docs/compatibility/product-scope.json')
for x in scope['assessments']:
 if x['id']=='ASSESS-STORE-001':x['sha256']=sha(E/'assess-store-001-review.json')
write(R/'docs/compatibility/product-scope.json',scope)
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','apps/admin','packaging/sample-data','Cargo.toml','Cargo.lock','rust-toolchain.toml'],text=True).splitlines();inputs={n:sha(R/n) for n in sorted(set(names)) if '/.env' not in n and (R/n).is_file()}
outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name not in ['finalize.py','finalize-run.log','checkpoint.json']};outputs[a['path']]=a['sha256'];outputs.update(admin['outputs'])
write(E/'candidate-binding.json',{'inputs':inputs,'outputsWithoutSelfOrReceipts':outputs,'scope':summary});outputs[rel(E/'candidate-binding.json')]=sha(E/'candidate-binding.json')
gates=[{'name':n,'exit':0,'evidence':rel(E/f)} for n,f in [('live-http','native-results.json'),('admin-tests','admin-reuse.json'),('admin-lint','admin-reuse.json'),('admin-production-build','admin-reuse.json'),('postgis-debug','summary.json'),('postgis-release','summary.json'),('postgis-clippy','clippy.log'),('native-release-build','artifact.json')]]
write(E/'a-postgis-primary-key-discovery-receipt.json',{'schemaVersion':1,'findingId':'A-POSTGIS-PRIMARY-KEY-DISCOVERY','baseline':summary['baselineCommit'],'reference':review['reference'],'inputs':inputs,'outputs':outputs,'gates':gates,'scope':summary})
write(E/'checkpoint.json',{'status':summary['status'],'assessment':'ASSESS-STORE-001','overallComplete':False,'lastSuccessfulGate':'nativeHTTP6 comparisons plus anonymous denial; owned services stopped','next':'Regenerate/audit roadmap; prior broad Native receipts remain on previous candidate. Then common requalification and A-POSTGIS-CONNECTION-LIFECYCLE.','summary':summary})
print(json.dumps({'sourceInputs':len(inputs),'contracts':15,'debug':42,'release':42,'pairs':6,'nativeSha256':a['sha256']}))
