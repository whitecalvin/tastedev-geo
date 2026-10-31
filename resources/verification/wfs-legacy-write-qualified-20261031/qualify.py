from pathlib import Path
import json,hashlib,shutil,subprocess,re,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;OLD=R/'resources/verification/wfs-global-levels-qualified-20261031';Q=R/'resources/verification/wfs-legacy-write-qualified-20261031'
def read(p):return json.loads(p.read_text('utf-8'))
def write(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def rel(p):return p.relative_to(R).as_posix()
def count(n):
 text=(E/n).read_text('utf-8');v=re.findall(r'test result: ok\. (\d+) passed; 0 failed;',text);assert v,n;return sum(map(int,v))
assert not Q.exists();native=R/'artifacts/build/wfs-legacy-write-20261031/final-candidate/tastegeo-server.exe';nativeSha=sha(native);build=read(E/'admin-build.json');admin=R/build['standalone'];buildId=build['buildId'];assert (admin/'.runtime/wfs-legacy-write-20261031/BUILD_ID').read_text().strip()==buildId
for n,num in [('native-final-matrix.json',108),('native-final-extra.json',24),('native-final-capabilities.json',12),('native-final-roundtrip.json',10)]:
 d=read(E/n);assert d['count']==num and not d.get('functionalFailures'),n
assert read(E/'legacy-selected-comparison.json')['equal']==60 and read(E/'legacy-selected-comparison.json')['different']==48
assert read(E/'capabilities-comparison.json')['equal']==12 and read(E/'capabilities-comparison.json')['different']==0
assert read(E/'wfs2-selected-comparison.json')['equal']==68 and read(E/'wfs2-selected-comparison.json')['different']==28
for n,num in [('workspace-regression-comparison.json',282),('common-regression-results.json',168),('native-configured-r4-results.json',117)]:
 d=read(E/n);assert d['equal']==num and d['different']==0,n
for n in ['native-wfs2-regression.json','native-restart-concurrency.json','gml-broker-results.json','minimum-role-proof.json','modes-final-results.json']:assert read(E/n)['pass'],n
http=read(E/'http-final-resume-results.json');assert http['pass'] and len(http['cases'])==66 and http['nativeSha256']==nativeSha and http['adminBuildId']==buildId
assert count('debug-wfs-axes-final.log')==117
assert '274 passed; 3 failed; 8 ignored' in (E/'debug-server-axes-final.log').read_text('utf-8')
for n in ['disconnected_http_client_is_bounded_by_stream_deadline','graceful_shutdown_completes_server_task','jwt_bearer_tokens_sign_users_in']:assert count('debug-resume-'+n+'.log')==1
assert count('debug-server-bins-final.log')==17
release={n:count(n) for n in ['release-wfs-final.log','release-server-wfs_legacy.log','release-server-global_wfs.log','release-server-workspace_service.log']};assert sum(release.values())==125
for n in ['clippy-axes-resume.log','clippy-wfs-final.log']:assert 'Finished `dev`' in (E/n).read_text('utf-8') and 'error:' not in (E/n).read_text('utf-8')
assert not (E/'format-final.log').read_text('utf-8').strip()
assert 'Finished `release`' in (E/'release-build-axes.log').read_text('utf-8')
assert read(E/'admin-gates.json')['gates'][-1]['exit']==0
assert 'ℹ pass 6' in (E/'admin-rest-help-resume.log').read_text('utf-8')
for n,h in read(E/'admin-input-restoration.json').items():assert sha(R/'apps/admin'/n)==h,n
history=read(E/'preservation-before.json');history.update(read(OLD/'preservation-before.json'));assert all(sha(R/p)==h for p,h in history.items())
initial=read(E/'initial-inputs.json');samples={n:h for n,h in initial.items() if n.startswith('packaging/sample-data/')};assert len(samples)==242 and all(sha(R/p)==h for p,h in samples.items())
assert read(E/'shutdown.json')['ownedClusterStopped'] and not read(E/'shutdown.json')['operationalTargetsChanged']
# Admin code/test/lint inputs did not change, apart from regenerated route metadata.
adminDelta=[n for n,h in initial.items() if n.startswith('apps/admin/') and sha(R/n)!=h];assert adminDelta==['apps/admin/lib/help/rest-routes.json'],adminDelta
reuse={'priorCandidate':rel(OLD),'initialSourceInputsVerified':len(initial),'preservedHistoricalFiles':len(history),'samples':242,'adminTests':378,'adminLint':'Reused: all JS/TS/test/package/lock/lint inputs unchanged; route metadata only changed, scoped rest-help6 and new TypeScript production build passed.','adminMetadataChanged':adminDelta,'oldUi26':'Historical only, not current qualification','nativeServerLint':'Current server/all targets and unchanged production WFS dependency passed clippy-axes-resume; later WFS test expectation-only delta checked in clippy-wfs-final','debugResume':'Full WFS117; server274 pass plus exactly3 socket/JWKS cases resumed outside sandbox; bin17 pass; ignored8 unchanged','sourceOnlyNoRuntimeClaim':'No rendering251 or unrelated crates rerun/promoted; unchanged inputs preserve historical evidence','reference':'Core equivalence and297JAR/15launcher/class hashes rechecked; WAR revision fbf8bbc9 differs from active43aad8a, excludes changed extension/community'}
write(E/'reuse-boundary.json',reuse)
section=f'''## WFS 1.0·1.1 쓰기·잠금 — 2026-10-31

**SCOPED_WFS_LEGACY_WRITE_DEV_VERIFIED · A-WFS-LEGACY-WRITE-PROFILES**. main `6dea4c2` 위 기존 변경을 보존한 미커밋 후보입니다. 고정 GeoServer **3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb** 코어와 비교했으며 WAR의 fbf8bbc9 리비전·JAR297·호스트15 입력을 재확인했습니다. Native SHA256 `{nativeSha}`, Admin build `{buildId}`입니다. extension/community 동등성으로 확대하지 않습니다.

지원하는 단일 원자적 쓰기 백엔드에서 1.0·1.1 Insert·Update·Delete, XML/KVP LockFeature·GetFeatureWithLock, 직접 LockId, 분 단위 expiry, 기본 GML2/GML3.1 응답과 서비스 수준별 광고를 구현했습니다. 1.0 실행 실패는 롤백 후 FAILED, 1.1은 OWS 예외를 반환합니다. 1.1의 엄격한 EPSG URN 입력과 GML 출력 축 순서를 수정했습니다. 기존 WFS2 복구 저장 API는 1.x를 실행 전400으로 거부해 기존 복구 키와 결과 형식을 보존합니다.

최소 권한 PostGIS 역할에서 Native/기준 각각 업무108·추가24·FID/재투영10조건이 통과했습니다. Capabilities의 전역/피처 작업·GET/POST 바인딩·MIME12조건은 일치합니다. 기본 일반/잠금 GML8, 복구 API 버전 경계3, 기존 WFS2 업무96, 재시작/동시 설정60을 확인했습니다. legacy 선택 응답60일치/48차이, WFS2는68일치/28차이입니다. legacy48건은 기존 Native401/403 인증·권한 경계와 기준의 HTTP200 예외 차이이며, 기준의 타 쓰기 사용자 토큰 해제 허용도 따라 하지 않았습니다. 전체 XML/메시지/스키마가 같은 것으로 계산하지 않습니다.

회귀는 워크스페이스282·공통OWS168·설정버전117·모드126+생명주기6·동일 Native/Admin HTTP63+응답 주입 브라우저3이 통과했습니다. Debug WFS117·Server294(ignored8), 관련 Release125·적용 Clippy·변경 파일 Format·Release 개발 빌드·Admin 새 생산 설정 빌드·도움말6이 통과했습니다. 소켓 제한으로 실패한 Debug3건만 외부 권한에서 재개했고 나머지 통과 구간을 재사용했습니다. Admin 기존378검사/린트는 코드·설정·의존성 동일 해시 범위로 재사용했습니다. 과거 UI26은 현재 후보의 실제 UI 인수라고 주장하지 않습니다.

다음은 **A-WFS-ROUTED-WRITE-PROFILES**, 이후 **A-OWS-EXCEPTION-PROFILES**입니다. legacy의 전체 GML 스키마·예약 속성 이름·추가 형식/ID 생성 모드는 **B-WFS-LEGACY-PAYLOAD-PARITY**로 남깁니다. 혼합/다중 백엔드 원자성, 완전한 오류·페이로드 동등성 및 외부 인수는 미완료입니다. WFS-004·A단계·전체 제품 완료가 아닙니다.

과거 정본 {len(history)}파일·샘플242·원본 구성·기존 변경·운영 데이터·초안/복구 키/캐시를 보존했습니다. 소유한 격리 서비스만 종료했고 DB/자료는 유지했습니다. 패키지·설치 시험·운영 배포·버전/태그·커푸는 수행하지 않았습니다. 정본: `resources/verification/wfs-legacy-write-qualified-20261031/RESULT.ko.md`. 아래 이전 섹션은 각 당시 후보의 역사적 기록입니다.
'''
(E/'status-section.ko.md').write_text(section,encoding='utf-8')
for name in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','apps/admin/IMPLEMENTATION_STATUS.md','docs/PRODUCT_COMPLETION_PLAN.md']:
 p=R/name;s=p.read_text('utf-8');title,rest=s.split('\n',1);p.write_text(title+'\n\n'+section+'\n'+rest.lstrip('\n'),encoding='utf-8')
Q.mkdir()
# Public top-level evidence only. Private auth/data/runtime directories never copied.
exclude={'edit-source.py','docs-update.py','reference-resume.py','checkpoint.json'}
for p in E.iterdir():
 if p.is_file() and p.suffix in {'.py','.mjs','.json','.md','.log','.sql','.zip'} and p.name not in exclude:shutil.copyfile(p,Q/p.name)
for p in E.iterdir():
 if p.is_dir() and p.name.endswith('-bodies'):
  with zipfile.ZipFile(Q/(p.name+'.zip'),'w',zipfile.ZIP_DEFLATED) as z:
   for b in sorted(p.glob('*.bin')):z.write(b,b.name)
for n in ['core-equivalence.json','launcher-build.json']:shutil.copyfile(OLD/n,Q/n)
normalization={}
for p in Q.iterdir():
 if p.suffix in {'.json','.log','.py','.mjs','.md','.sql'}:
  text=p.read_text('utf-8');fixed='\n'.join(v.rstrip(' \t') for v in text.splitlines())+'\n'
  if text!=fixed:normalization[p.name]={'rawSha256':sha(p)};p.write_text(fixed,encoding='utf-8');normalization[p.name]['publicSha256']=sha(p)
write(Q/'public-copy-normalization.json',normalization);(Q/'RESULT.ko.md').write_text('# WFS legacy 쓰기 검증 결과\n\n'+section,encoding='utf-8')
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','apps/admin','packaging/sample-data','Cargo.toml','Cargo.lock','rust-toolchain.toml'],text=True).splitlines();names=sorted(set(n for n in names if '/.env' not in n and (R/n).is_file()));inputs={n:sha(R/n) for n in names};assert len(inputs)==1112,len(inputs)
changed=[n for n,h in initial.items() if inputs.get(n)!=h];added=sorted(set(inputs)-set(initial));assert set(changed)=={'apps/admin/IMPLEMENTATION_STATUS.md','apps/admin/lib/help/rest-routes.json','crates/tastegeo-server/src/edit_operations.rs','crates/tastegeo-server/src/lib.rs','crates/tastegeo-wfs/src/lib.rs'},changed;assert added==['crates/tastegeo-server/src/wfs_legacy.rs','crates/tastegeo-wfs/src/legacy_write.rs']
gates={'status':'SCOPED_WFS_LEGACY_WRITE_DEV_VERIFIED','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'nativeSha256':nativeSha,'adminBuildId':buildId,'legacyFunctionalPerProduct':{'workflow':108,'extra':24,'roundtrip':10},'capabilitiesSelected':{'equal':12,'different':0},'legacySelected':{'equal':60,'different':48,'difference':'Native401/403 permission envelopes vs reference HTTP200 exceptions'},'gmlAxisCases':8,'recoveryVersionGuard':3,'wfs2Functional':96,'wfs2Selected':{'equal':68,'different':28},'workspaceRegression':282,'commonRegression':168,'configuredVersionsRegression':117,'modes':126,'lifecycle':6,'http':63,'responseInjectedBrowser':3,'concurrentSettings':60,'debugWfs':117,'debugServerUnique':294,'debugServerIgnored':8,'release':release,'releaseTotal':125,'adminRestHelp':6,'admin':reuse,'preservedHistoricalFiles':len(history),'samples':242,'shutdown':read(E/'shutdown.json'),'overallComplete':False,'scope':'Bounded default legacy write/lock profiles, minimum-role atomic single-backend; not full GML/format/id-generation/error or mixed-backend parity; no external acceptance'}
write(Q/'gates-final.json',gates)
outputs={}
for parent in [admin,native.parent]:
 for p in parent.rglob('*'):
  if p.is_file():outputs[rel(p)]=sha(p)
for p in Q.iterdir():
 if p.is_file():outputs[rel(p)]=sha(p)
for name in ['resources/guides/wfs-legacy-write-20261031/README.ko.md','docs/releases/next.md','tools/generate-feature-inventory.ps1','docs/compatibility/feature-inventory.csv','IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']:outputs[name]=sha(R/name)
write(Q/'candidate-binding.json',{'inputs':inputs,'outputsWithoutSelfOrReceipts':outputs,'changedSincePrior':changed,'addedSincePrior':added,'nativeSha256':nativeSha,'adminBuildId':buildId,'reusedFrom':rel(OLD),'scope':gates['scope']});outputs[rel(Q/'candidate-binding.json')]=sha(Q/'candidate-binding.json')
scope=read(R/'docs/compatibility/product-scope.json');template=read(OLD/'a-wfs-global-service-levels-receipt.json');reference=template['reference'].copy();reference.update(binding=rel(Q/'core-equivalence.json'),bindingSha256=sha(Q/'core-equivalence.json'),provenance=rel(Q/'core-equivalence.json'))
for f in scope['findings']:
 if f['id']=='A-WFS-LEGACY-WRITE-PROFILES':
  f.update(status='implemented-scoped',summary='Bounded legacy1.0/1.1 CRUD, XML/KVP locks and default GML profiles measured on minimum-role writable PostGIS;108+24+10 cases per product, capabilities12 equal. Permission envelopes/account-bound ownership intentionally retained; full payload and error profiles remain separate.',qualificationScope=gates['scope'],requiredGates=['native-debug','native-clippy','native-release-build','native-release-tests'])
  f['paths']+=['crates/tastegeo-wfs/src/legacy_write.rs','crates/tastegeo-server/src/wfs_legacy.rs','crates/tastegeo-server/src/edit_operations.rs']
 if not f.get('receipt') and f['id']!='A-WFS-LEGACY-WRITE-PROFILES':continue
 prev=R/f['receipt'] if f.get('receipt') else None;name=prev.name if prev else 'a-wfs-legacy-write-profiles-receipt.json';prior=read(prev) if prev else template
 green={x['name'] for x in prior['gates'] if x['exit']==0};green.update(['native-debug','native-clippy','native-release-build','native-release-tests','live-http','admin-tests','admin-lint','admin-production-build'])
 record={'schemaVersion':1,'findingId':f['id'],'baseline':gates['baselineCommit'],'reference':reference,'inputs':inputs,'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'gates-final.json; reuse-boundary.json; final same-pair HTTP'} for n in sorted(green)],'nativeSha256':nativeSha,'adminBuildId':buildId,'provenance':gates,'scope':[gates['scope'],'Current regressions only preserve previously scoped contracts, not whole feature/stage acceptance. All measured differences remain recorded.'],'reusedFrom':{'path':rel(prev),'sha256':sha(prev),'changedInputs':changed,'addedInputs':added} if prev else {'new':True}}
 write(Q/name,record);f['receipt']=rel(Q/name)
assert not any(f['id']=='B-WFS-LEGACY-PAYLOAD-PARITY' for f in scope['findings'])
scope['findings'].append({'id':'B-WFS-LEGACY-PAYLOAD-PARITY','stage':'B','risk':2,'features':['WFS-004'],'dependsOn':['A-WFS-LEGACY-WRITE-PROFILES','A-WFS-ROUTED-WRITE-PROFILES'],'status':'needs-analysis','summary':'Default legacy geometry/FID is measured; full GML schema and reserved property QName (reference gml:name vs Native qa:name), additional output formats, handles and Insert identifier-generation modes remain unqualified. Do not treat bounded CRUD as full legacy parity.','paths':['crates/tastegeo-wfs/src/lib.rs','crates/tastegeo-wfs/src/legacy_write.rs'],'acceptance':['Compare full legacy Transaction/locked-feature schemas and property typing with pinned3.x; test reserved GML property names, handles, supported identifier modes and output formats.','Keep authorization, atomic rollback, token ownership, input/output limits and WFS2 recovery isolation; do not advertise unsupported formats.']})
for a in scope['assessments']:
 prev=R/a['path'];rec=read(prev)
 if 'A-WFS-LEGACY-WRITE-PROFILES' not in a['findingIds']:a['findingIds'].append('A-WFS-LEGACY-WRITE-PROFILES')
 a['remainingFindings']=[n for n in a['remainingFindings'] if n!='A-WFS-LEGACY-WRITE-PROFILES']
 if 'B-WFS-LEGACY-PAYLOAD-PARITY' not in a['remainingFindings']:a['remainingFindings'].append('B-WFS-LEGACY-PAYLOAD-PARITY')
 rec.update(reference=reference,findingIds=a['findingIds'],remainingFindings=a['remainingFindings'],verification=gates,historicalReview={'path':rel(prev),'sha256':sha(prev)},limitations=['Bounded legacy and earlier scoped contracts only; intentional permission/ownership differences, full payload parity, routed atomicity and external acceptance remain.'])
 path=Q/prev.name;write(path,rec);a.update(path=rel(path),sha256=sha(path))
scope['reference']['provenance']=reference['binding'];write(R/'docs/compatibility/product-scope.json',scope)
checkpoint={'status':gates['status'],'finding':'A-WFS-LEGACY-WRITE-PROFILES','canonical':rel(Q),'baseline':gates['baselineCommit'],'nativeSha256':nativeSha,'adminBuildId':buildId,'next':['A-WFS-ROUTED-WRITE-PROFILES','A-OWS-EXCEPTION-PROFILES','B-WFS-LEGACY-PAYLOAD-PARITY'],'overallComplete':False,'gates':gates};write(E/'checkpoint.json',checkpoint);write(Q/'checkpoint.json',checkpoint)
print(json.dumps({'receipts':len(list(Q.glob('*-receipt.json'))),'inputs':len(inputs),'outputs':len(outputs),'preserved':len(history),'nativeSha256':nativeSha,'adminBuildId':buildId}))
