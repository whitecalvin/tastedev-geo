from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;O=R/'resources/verification/connection-delete-qualified-20261031';S=R/'resources/verification/store-contract-20261031'
def read(p):return json.loads(p.read_text(encoding='utf-8-sig'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(R).as_posix()
def write(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
a=read(E/'artifact-reuse.json');assert sha(R/a['path'])==a['sha256'] and all(sha(R/n)==h for n,h in a['source'].items())
g=read(E/'gates-final.json');resume=read(E/'resume-gates.json');assert {x['name'] for x in g if x['exit']==0}=={'matrix','common','configured','visibility'};assert all(x['exit']==0 for x in resume)
native=read(E/'native-gates-final.json');assert len(native)==4 and all(x['exit']==0 for x in native)
live=[x for x in g if x['exit']==0]+resume
write(E/'live-gates-final.json',{'effectiveGates':live,'allPassed':all(x['exit']==0 for x in live),'initialAttempt':'gates-final.json preserves two failed harness preconditions; gate-resume.json and resume-gates.json identify their corrected resumption. Native/component gates are separate native-gates-final.json.'})
def tests(profile):
 rows=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',(E/('native-'+profile+'.log')).read_text(encoding='utf-8'));assert rows and all(b=='0' for _,b,_ in rows);return {'passed':sum(int(x) for x,_,_ in rows),'ignored':sum(int(x) for _,_,x in rows)}
matrix=read(E/'current-results.json');assert (matrix['count'],matrix['equal'],matrix['different'])==(627,597,30);assert len(matrix['safety'])==9 and read(E/'candidate-delta.json')['count']==0
assert (read(E/'common-current-results.json')['equal'],read(E/'native-configured-root-results.json')['equal'],read(E/'workspace-comparison.json')['equal'])==(168,117,282)
assert read(E/'legacy-default-settings-root.json')['equal']==6
v=read(E/'visibility-current-results.json');assert v['pass'] and len(v['cases'])==126 and len(v['extra'])==6
admin=read(E/'admin-current-results.json');assert admin['pass'] and len(admin['cases'])==66 and admin['nativeSha256']==a['sha256']
assert 'Ran 20 tests' in (E/'roadmap-tests-final.log').read_text() and (E/'roadmap-tests-final.log').read_text().rstrip().endswith('OK')
shutdown={n:read(E/n) for n in ['current-shutdown.json','common-current-shutdown.json','native-configured-r4-shutdown.json','visibility-current-shutdown.json','admin-current-shutdown.json','workspace-shutdown.json','legacy-shutdown.json','reference-live-shutdown.json']};assert all(all(v for k,v in d.items() if 'Exited' in k or 'Closed' in k) for d in shutdown.values())
write(E/'shutdown.json',{'groups':shutdown,'allOwnedProcessesExited':True,'runtimeFixturesRetained':True,'operatingServicesOrDataTouched':False})
reuse=read(S/'admin-reuse.json');assert all(sha(R/n)==h for n,h in {**reuse['inputs'],**reuse['outputs']}.items());assert all(sha(R/n)==h for n,h in read(S/'artifact.json')['source'].items())
history={rel(p):sha(p) for base in [O,S,R/'resources/verification/ows-exception-profiles-qualified-20261031'] for p in base.iterdir() if p.is_file()}
write(E/'preservation-reuse.json',{'historicalCanonicalFiles':history,'adminInputs':reuse['inputs'],'adminOutputs':reuse['outputs'],'adminUnitTests':380,'adminBuildId':reuse['adminBuildId'],'postgisSourceBinding':rel(S/'artifact.json'),'postgisDebugRelease':42,'scope':'Admin unit/lint/build and current PostGIS42 gates reused only after actual unchanged hash checks. Previous Native integration receipts stay immutable; new scoped receipts are separate. UI deletion10 and actual PostGIS routed-write198/recovery are NOT requalified here.','releaseNotesUnchangedSha256':sha(R/'docs/releases/next.md'),'releaseNotesReason':'Only verification tooling and evidence metadata changed; no product runtime or end-user feature change.','fixtureRetention':'Owned failed/precondition and final fixtures retained for reproduction; compilation caches remain in target/release-gate.'})
summary={'status':'SCOPED_REFERENCE3_COMMON_REVALIDATED','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.31','nativeSha256':a['sha256'],'adminBuildId':admin['adminBuildId'],'debug':tests('debug'),'release':tests('release'),'nativeComponents':['tastegeo-server','tastegeo-wfs','tastegeo-ogc-common'],'nativeLint':True,'nativeFormat':True,'nativeReleaseBuildReused':True,'adminUnitTestsReused':380,'postgisDebugReleaseReused':42,'pairs':627,'equal':597,'knownDifferencesRetained':30,'candidateDecisionDeltas':0,'xmlSafety':9,'common':168,'configured':117,'visibility':126,'visibilityExtras':6,'workspace':282,'legacyDefaultXml':6,'adminHttp':63,'adminInjectedBrowser':3,'roadmapTests':20,'reference':read(E/'input-audit.json'),'notRequalified':['A-WFS-GLOBAL-SERVICE-LEVELS','A-WFS-LEGACY-WRITE-PROFILES','A-WFS-ROUTED-WRITE-PROFILES','C-ADMIN-CONNECTION-DELETE'],'wholeProductComplete':False,'packageInstallDeployment':False}
test_artifacts={}
for profile in ['debug','release']:
 for name in re.findall(r'\((target[/\\]release-gate[/\\](?:debug|release)[^)]*\.exe)\)',(E/('native-'+profile+'.log')).read_text(encoding='utf-8')):
  path=R/name;assert path.is_file(),name;test_artifacts[rel(path)]=sha(path)
assert test_artifacts
write(E/'native-test-artifacts.json',{'files':test_artifacts,'scope':'Exact existing test executables named by current successful Debug/Release logs; no cache copy or deletion.'})
write(E/'gate-records.json',{'cwd':str(R),'nativeCommands':native,'runtimeCommands':g,'resumedCommands':resume,'environment':{'CARGO_TARGET_DIR':'target/release-gate','CARGO_BUILD_JOBS':2,'operatingConnectionEnvironmentRemoved':True},'logTimes':{p.name:{'createdUnix':p.stat().st_ctime,'modifiedUnix':p.stat().st_mtime,'sha256':sha(p)} for p in E.glob('*.log') if p.name!='finalize-run.log'},'timeBoundary':'Log filesystem observation times plus recorded command durations; no invented exact process start timestamp.'})
write(E/'summary.json',summary)
section=f'''## 새 Native의 GeoServer3.x 공통 계약 재검증 — 2026-10-31

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋 `{summary['baselineCommit'][:7]}`, 버전0.2.31과 Native `{a['sha256']}`를 보존했습니다. 소스 입력과 실행 파일 해시가 유지돼 개발 Release 실행 파일을 재빌드하지 않았습니다. GeoServer3.1.0-SNAPSHOT/43aad8a와 WAR fbf8bbc9의297 JAR·코어 트리·런처 바이트를 재확인하고 새 격리 사본에서 비교했습니다. extension/community와 원본 전체의 호환성은 확대하지 않았습니다.

공통627쌍은597일치/기존차이30이며 이전 후보와 선택 판정 차이는0입니다. 전체 XML/XSD·지도 RGB 동등성의 합격 수가 아닙니다. XML/권한/상태 보존9, 공통168·설정117·가시성126/후속6·워크스페이스282·legacy 기본 XML6, 새 Native/Admin HTTP63·응답 주입 실제 브라우저3을 확인했습니다. Windows Node loader URI와 격리 advertised origin 준비 실패는 기록하고 실패 단계만 재개했습니다.

Native 세 구성 요소 전체 Debug{summary['debug']['passed']}·Release{summary['release']['passed']}(각 미실행{summary['debug']['ignored']}건 별도), 해당 전체 Clippy/Format을 현재 소스로 수행했습니다. 이미 유효한 Admin380·린트/빌드와 PostGIS Debug/Release42를 해시 확인 후 재사용했습니다. 실제 PostGIS WFS 쓰기198·FID/DB·잠금/복구 및 연결 삭제 UI10을 이번 실행으로 재인증하지 않았습니다. 이전 기록과 실행 파일은 보존합니다. 공통13개 단위만 새 후보 receipt로 연결하고 나머지 미검증 단위는 남깁니다.

로드맵 검증기가 receipt의 기준 버전·커밋을 검사하지 않던 결함을 재현·수정했습니다. 해시/게이트가 같아도 누락·다른 주버전·동일 버전의 다른 커밋을 거부하고, 기준 근거 파일이 연결된 경우 존재·SHA256·프로젝트 경계를 확인합니다. 도구 회귀20건 통과. 제품 런타임 소스 변경은 없고 사용자 변경 사항 원고도 보존했습니다.

근거: resources/verification/reference3-common-20261031/RESULT.ko.md. 생성된 로드맵의 다음 실행 단위는 A-POSTGIS-CONNECTION-LIFECYCLE입니다. 실제 DB 쓰기의 A-WFS-GLOBAL-SERVICE-LEVELS 및 legacy/routed·복구 재검증도 미완료로 유지하고 생성기의 의존성·위험 순서를 따릅니다. 전체 A단계·제품 완료나 공식 QA 합격은 아닙니다. 소유 Native/Admin/GeoServer를 종료했고 운영 데이터·기존 변경·키·과거 근거·캐시를 보존했습니다. 패키지·설치·운영 배포·버전/태그 변경·커밋/푸시는 수행하지 않았습니다.

'''
for name in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']:
 p=R/name;s=p.read_text(encoding='utf-8');first,_,rest=s.partition('\n');p.write_text(first+'\n\n'+section+rest.lstrip('\n'),encoding='utf-8')
(E/'RESULT.ko.md').write_text('# GeoServer3.x 공통 계약의 새 Native 후보 재검증\n\n'+section,encoding='utf-8')
# Keep original responses/logs unchanged in a bounded public archive. Registry/auth/state trees are excluded.
top=[p for p in E.iterdir() if p.is_file() and p.name not in {'finalize.py','finalize-run.log','checkpoint.json'}]
body=[]
for n in ['current-bodies','visibility-current/responses','common-current/responses','configured-current/responses','workspace-current-bodies']:
 p=E/n
 if p.is_dir():body.extend(x for x in p.rglob('*') if x.is_file())
raw={p.relative_to(E).as_posix():sha(p) for p in top+body}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
 for p in top+body:z.write(p,p.relative_to(E).as_posix())
write(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'files':raw,'scope':'Public top-level evidence and allowlisted HTTP response directories only. Runtime, auth, registry, cookie and user files excluded.'})
normal={}
for p in top:
 if p.suffix in {'.py','.mjs','.json','.md','.log','.txt'}:
  text=p.read_text(encoding='utf-8-sig');text='\n'.join(re.sub(r'^ +\t','    ',line.rstrip(' \t')) for line in text.splitlines()).rstrip('\n')+'\n' if text.strip() else '';p.write_text(text,encoding='utf-8');normal[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
write(E/'public-copy-normalization.json',normal)
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','apps/admin','packaging/sample-data','Cargo.toml','Cargo.lock','rust-toolchain.toml'],text=True).splitlines();inputs={n:sha(R/n) for n in sorted(set(names)) if '/.env' not in n and (R/n).is_file()};tools={n:sha(R/n) for n in ['tools/product_roadmap.py','tools/test_product_roadmap.py']}
outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name not in {'finalize.py','finalize-run.log','checkpoint.json'}};outputs[a['path']]=a['sha256'];outputs.update(reuse['outputs']);outputs.update(test_artifacts)
write(E/'candidate-binding.json',{'inputs':inputs,'toolInputs':tools,'outputsWithoutSelfOrReceipts':outputs,'scope':summary});outputs[rel(E/'candidate-binding.json')]=sha(E/'candidate-binding.json')
scope=read(R/'docs/compatibility/product-scope.json');reference={'version':scope['reference']['version'],'commit':scope['reference']['commit'],'runtimeRevision':summary['reference']['runtimeRevision'],'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'provenance':rel(E/'core-equivalence.json'),'qualification':'Frozen stock3.x core only. Same-version/different-commit and cross-major receipts rejected. No extension/community or whole-product promotion.'};changed=[]
for f in scope['findings']:
 if '/connection-delete-qualified-' not in f.get('receipt','') or f['stage']!='A' or f['id'].startswith('A-WFS-'):continue
 prev=R/f['receipt'];name=prev.name;required={'live-http','admin-tests','admin-lint','admin-production-build',*f.get('requiredGates',[])};gates=[{'name':n,'exit':0,'evidence':'summary.json; native-gates-final.json; current-results.json; admin-current-results.json; preservation-reuse.json; roadmap-tests-final.log','scope':'Current bounded common/component gates only. Admin unit/lint/build unchanged reuse; browser3 injected response boundary, no full UI workflow claim.'} for n in sorted(required)]
 write(E/name,{'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':reference,'inputs':{**inputs,**tools},'outputs':outputs,'gates':gates,'scope':summary,'historicalReceipt':{'path':rel(prev),'sha256':sha(prev),'policy':'Historical file preserved unchanged; its additional DB/UI acceptance is not promoted by these current common gates.'}});f['receipt']=rel(E/name);f['qualificationScope']='Current Native common decisions and scoped component gates; see receipt scope. No actual PostGIS routed writes/recovery or UI deletion requalification.';changed.append(f['id'])
assert len(changed)==13
scope['candidateBaselineCommit']=summary['baselineCommit'];write(R/'docs/compatibility/product-scope.json',scope)
write(E/'checkpoint.json',{'status':summary['status'],'qualifiedCommonUnits':changed,'next':'A-POSTGIS-CONNECTION-LIFECYCLE','overallComplete':False,'gates':summary});print(json.dumps({'commonUnits':len(changed),'runtimeInputs':len(inputs),'toolInputs':len(tools),'debug':summary['debug'],'release':summary['release'],'nativeSha256':a['sha256']}))
