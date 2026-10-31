"""Qualify one final candidate and retain every historical evidence file."""
from pathlib import Path
import hashlib,json,re,shutil,subprocess,zipfile
ROOT=Path.cwd();RAW=Path(__file__).resolve().parent
OLD=ROOT/'resources/verification/ows-configured-versions-qualified-20261031'
OUT=ROOT/'resources/verification/ows-workspace-services-qualified-20261031';OUT.mkdir(exist_ok=True)
def read(p):return json.loads(Path(p).read_text('utf-8'))
def write(p,d):Path(p).write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def sha(p):
 with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def rel(p):return Path(p).relative_to(ROOT).as_posix()
baseline='6dea4c2f37f4aef6a3e127ad693d0db45c9b8d6b'
native=ROOT/'artifacts/build/ows-workspace-services-20261031/final/tastegeo-server.exe'
native_hash=sha(native);assert native_hash=='86396433e927327da687e6be55facd3a524743a69534d00286a3ae408bbc4080'
admin=ROOT/'apps/admin/.runtime/workspace-services-20261031/standalone';admin_id='hukMafOdQWyKn4PrYbrq8'
assert (admin/'.runtime/workspace-services-20261031/BUILD_ID').read_text().strip()==admin_id
node=ROOT/'resources/verification/node-security-20261029/node.exe'
assert sha(node)=='1c331340fa6cac5e4294725959070a143fa0507195a78ad77eed7943f719aac9'
historical=read(RAW/'preservation-before.json')
assert len(historical)==600 and all(sha(ROOT/p)==h for p,h in historical.items())
core=read(RAW/'core-equivalence.json')
runtime=ROOT/'resources/verification/reference3-runtime-20261030/runtime'
assert all(sha(runtime/p)==h for p,h in core['libraries'].items())
host=read(RAW/'launcher-build.json');assert all(sha(p)==h for p,h in host['inputs'].items())
assert sha(runtime.parent/'launcher/ReferenceServer.class')==host['classSha256']
original=Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver')
assert sha(original/'src/web/app/target/geoserver.war')==core['artifactSha256']
for p,h in read(RAW/'admin-input-restoration.json').items():assert sha(ROOT/'apps/admin'/p)==h
for name in ['differential.json','native-configured-results.json','baseline-final-results.json']:
 d=read(RAW/name);assert d['different']==0 and native_hash in [d.get('nativeSha256'),d.get('exeSha256')]
for name in ['admin-browser-results.json','http-final-r2-results.json']:
 d=read(RAW/name);assert d['pass'] and d['nativeSha256']==native_hash and d['adminBuildId']==admin_id
assert len(read(RAW/'admin-browser-results.json')['cases'])==26
for p in RAW.glob('*shutdown.json'):
 assert all(v is True for k,v in read(p).items() if k.startswith('owned') or k=='proxyClosed'),p.name

# Root-only explicit public types. No state/account/cookie/spool directories are copied.
safe_json=['admin-gates.json','admin-build.json','admin-build-invalidated.json','admin-input-restoration.json',
 'admin-browser-results.json','admin-browser-shutdown.json','baseline-final-results.json','baseline-final-shutdown.json',
 'core-equivalence.json','contract-source-binding.json','differential.json','http-final-r2-results.json','http-final-r2-shutdown.json',
 'launcher-build.json','line-ending-restoration.json','modes-final-results.json','modes-final-shutdown.json',
 'native-extra.json','native-shutdown.json','native-configured-results.json','native-configured-shutdown.json',
 'preservation-before.json','reference.json','reference-valid.json','reference-live-shutdown.json','reference-reuse.json',
 'reference-configured-valid.json','reference-xml.json','reference-results.json','reference-probes.json','reference-updates.json','reference-extra.json','reference-normalized.json','reuse-before.json']
for p in RAW.iterdir():
 if p.is_file() and (p.suffix in {'.py','.mjs','.log','.zip'} or p.name in safe_json):shutil.copyfile(p,OUT/p.name)
first=RAW/'browser-final/failure.json';shutil.copyfile(first,OUT/'browser-first-attempt.json')
assert sha(first)==read(RAW/'admin-browser-results.json')['reusedFrom']['sha256']
for folder in ['browser-final','browser-workspace']:
 for p in (RAW/folder).glob('*.png'):shutil.copyfile(p,OUT/(folder+'-'+p.name))
for folder in ['reference-bodies','reference-valid-bodies','native-bodies']:
 with zipfile.ZipFile(OUT/(folder+'.zip'),'w',zipfile.ZIP_DEFLATED) as z:
  for p in (RAW/folder).glob('*.bin'):z.write(p,p.name)
normalization={}
for p in OUT.iterdir():
 if p.suffix not in {'.py','.mjs','.json','.md','.log'}:continue
 text=p.read_text('utf-8');lines=text.splitlines()
 if any(l.endswith((' ','\t')) for l in lines):
  normalization[p.name]={'rawSha256':sha(p),'rawPath':rel(RAW/p.name)}
  p.write_text('\n'.join(l.rstrip(' \t') for l in lines)+'\n',encoding='utf-8')
  normalization[p.name]['publicSha256']=sha(p)
write(OUT/'public-copy-normalization.json',normalization)

def tests(name):
 text=(RAW/name).read_text('utf-8');found=re.findall(r'test result: ok\. (\d+) passed; 0 failed; (\d+) ignored',text)
 assert found and 'test result: FAILED' not in text,name
 return {'passed':sum(int(a) for a,b in found),'ignored':sum(int(b) for a,b in found)}
release={n:tests(n) for n in ['release-scope.log','release-negotiation.log','release-import.log','release-common.log']}
assert sum(v['passed'] for v in release.values())==26
gates={'status':'SCOPED_WORKSPACE_SERVICES_DEV_VERIFIED','baselineCommit':baseline,'worktreeDirty':True,
 'nativeSha256':native_hash,'adminBuildId':admin_id,'runtime':'24.22.2','runtimeSha256':sha(node),
 'runtimeChecks':{'workspace':237,'workspaceREST':57,'workspaceOWS':180,'global':117,'baseline':168,'different':0,'modes':126,'lifecycle':6,'http':63,'responseInjectedBrowser':3,'browser':26,'browserFresh':9,'browserReusedSamePair':17,'parallelRequests':40,'extraGroups':7},
 'debug':{'catalogServerFull':tests('debug-final.log'),'lastWorkspace':tests('debug-scope-final.log'),'lastImport':tests('debug-import-final.log'),
          'reuse':'OGC15 and WMS70 passed in debug-resume.log. Catalog25/sample1/server270+17 passed in debug-final.log. Late workspace guard/new test and catalog tests covered by final focused2+2 and runtime. Do not sum overlapping tests or claim a freshly rerun whole workspace.'},
 'lint':'Full workspace/all targets/all features clippy-final.log PASS; baseline vendor/cache warnings retained.',
 'release':{'productionBuild':'release-build.log PASS','relatedTests':release},
 'admin':{'tests':378,'general':374,'server':4,'resume':'373 passed initially; localhost connection1 passed outside sandbox. No full repeated suite.',
          'lint':'PASS','build':'admin-build-final-resume.log PASS with TypeScript; both generated TS inputs restored.',
          'resumes':'Last server source hash invalidated only compiled REST metadata. That final build hit sandbox CSS Node worker connection failure; only build resumed outside restriction.'},
 'format':{'changed12RustFiles':'PASS','workspace':'Prior unchanged catalog_visibility.rs formatting failure remains; no whole-workspace fmt pass claim.'},
 'fixtureResumes':['Missing internal dispatch arguments fixed before successful Debug.','Valid source COMPLETE initially rejected; fixed without modifying source sample.','Clippy wildcard import and needless borrow fixed.','Browser17 completed; checkbox ambiguity before new mutation fixed, then only new8+expired1 ran.','HTTP fixture SHA env missing rejected before Native start; correct SHA provided in r2.'],
 'pending':['A-OWS-EXCEPTION-PROFILES','Full virtual resource/alias/data equivalence and WMTS/GWC workspace settings','Strict i18n188/185 baseline and standalone tracing warning','Whole A-F and independent external acceptance'],
 'packageInstallDeployVersionTagCommit':False}
write(OUT/'gates-final.json',gates)
limits=[
 'Scoped WMS/WFS/WCS enabled/disabled versions/title/abstract/WFS limit/level policy and global fallback. Not every GeoServer ServiceInfo field or WMTS/GWC workspace policy.',
 '237 compares57 REST statuses/selected fields and180 OWS status/MIME/root/namespace/version/exception code/locator; not whole documents, message text, RGB or full virtual-service data parity.',
 'Initial237 capture reference.json omitted service name on creation and triggered stock NPE. Diagnostic only. reference-valid.json includes name and is the oracle.',
 'Empty disabled list is an independent override, not field inheritance. REST missing local setting404 differs intentionally from OWS global fallback; DELETE restores fallback.',
 'Trusted route scope and request-local immutable settings preserve parallel isolation. BASIC/TRANSACTIONAL restrict operations before feature-save broker; COMPLETE cannot grant unavailable backend capabilities.',
 'Unmeasured default/legacy/XML/error/namespace/grouped aliases remain A-OWS-EXCEPTION-PROFILES. GeoServer XML VERSION omission quirks from prior contract remain; version controls do not replace authorization.',
 'Browser26=17 completed same-pair cases plus resumed8 new help and expired1; new UI workflow is WMS help on actual Native/GeoServer. WFS/WCS are compared by HTTP237 and typed-sample tests, not claimed as all UI workflows.',
 'Frozen3.1.0-SNAPSHOT active43aad8a vs WARfbf8bbc9 core equivalence only; no2.27 oracle reuse or extension/community/whole-product promotion.',
 'Debug full affected components followed by relevant final tests; unchanged gates reused within documented source boundary. Related Release26 is not a full Release suite or phase acceptance.',
 'Existing full fmt/i18n/standalone tracing issues remain. Preserve historical600, samples242, old artifacts/caches/drafts/recovery keys and operating data. No package/install/deploy/version/tag/commit.']
summary={**{k:gates[k] for k in ['status','baselineCommit','worktreeDirty','nativeSha256','adminBuildId']},**gates['runtimeChecks'],'overallComplete':False,'next':'A-OWS-EXCEPTION-PROFILES','limits':limits}
write(OUT/'result.json',summary)
text=(ROOT/'IMPLEMENTATION_STATUS.md').read_text('utf-8').split('## ワークスペース',1)[0]
start=text.index('## 워크스페이스 서비스 설정');end=text.index('\n## 전역 서비스 비활성',start)
(OUT/'RESULT.ko.md').write_text('# 워크스페이스 서비스 설정 검증 결과\n\n'+text[start:end]+'\n',encoding='utf-8')
write(OUT/'source-contracts.json',{'reference':core['activeSourceCommit'],'contracts':{
 'REST workspace GET/PUT/DELETE':'src/restconfig/src/main/java/org/geoserver/rest/service/ServiceSettingsController.java',
 'Execution workspace policy and global fallback':'src/main/src/main/java/org/geoserver/ows/DisabledServiceCheck.java',
 'Native import/storage':'Catalog.workspace_services / ServiceSettings / service_settings::import/validate',
 'Native atomic management':'workspace_services::set_workspace_service / ReloadableOwsHandler::publish_catalog',
 'Native request binding':'RequestContext.workspace / workspace_services::bind_context / OwsHandler::handle_with_settings',
 'Admin workflow':'help restSamples9 with privilege+confirmation+bound target; generated routes185'},'sourceFiles':{p:sha(original/p) for p in ['src/restconfig/src/main/java/org/geoserver/rest/service/ServiceSettingsController.java','src/main/src/main/java/org/geoserver/ows/DisabledServiceCheck.java'] if (original/p).is_file()}})

scope_path=ROOT/'docs/compatibility/product-scope.json';scope=read(scope_path)
old=read(OLD/'a-ows-configured-versions-receipt.json')
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','apps/admin','packaging/sample-data','Cargo.toml','Cargo.lock','rust-toolchain.toml'],cwd=ROOT,text=True).splitlines()
names=sorted(set(p for p in names if '/.env' not in p and (ROOT/p).is_file()))
inputs={p:sha(ROOT/p) for p in names}
changed=[p for p,h in old['inputs'].items() if inputs.get(p)!=h]
outputs=old['outputs'].copy();assert all(sha(ROOT/p)==h for p,h in outputs.items())
for parent in [admin,native.parent]:
 for p in parent.rglob('*'):
  if p.is_file():outputs[rel(p)]=sha(p)
for p in OUT.iterdir():
 if p.is_file() and not p.name.endswith('-receipt.json') and not p.name.startswith('assess-'):outputs[rel(p)]=sha(p)
guide=ROOT/'resources/guides/ows-workspace-services-20261031/README.ko.md';outputs[rel(guide)]=sha(guide)
write(OUT/'candidate-binding.json',{'inputs':inputs,'changedSincePrior':changed,'newFiles':sorted(set(inputs)-set(old['inputs'])),'oldOutputsVerified':len(old['outputs']),'nativeSha256':native_hash,'adminBuildId':admin_id,'compiledAdminInputs':'Fresh build/lint/tests; documentation rebound without recompilation. Historical outputs preserved, not claimed as current build.'})
outputs[rel(OUT/'candidate-binding.json')]=sha(OUT/'candidate-binding.json')
reference=old['reference'].copy();reference.update(binding=rel(OUT/'core-equivalence.json'),bindingSha256=sha(OUT/'core-equivalence.json'))
names={g['name'] for g in old['gates'] if g['exit']==0}
receipt_gates=[{'name':n,'exit':0,'evidence':'gates-final.json; final pair runtime, source-scoped successful gate reuse'} for n in sorted(names)]
receipt_gates.append({'name':'native-format-workspace','exit':1,'reason':'Unchanged catalog_visibility.rs baseline'})
for f in scope['findings']:
 if not f.get('receipt') and f['id']!='A-OWS-WORKSPACE-SERVICES':continue
 previous=ROOT/f['receipt'] if f.get('receipt') else None
 name=previous.name if previous else 'a-ows-workspace-services-receipt.json'
 record={'schemaVersion':1,'findingId':f['id'],'baseline':baseline,'reference':reference,'inputs':inputs,'outputs':outputs,'gates':receipt_gates,
         'nativeSha256':native_hash,'adminBuildId':admin_id,'runtime':'24.22.2','runtimeSha256':sha(node),'provenance':summary,'scope':limits,
         'reusedFrom':{'path':rel(previous),'sha256':sha(previous),'changedInputs':changed} if previous else {'new':True}}
 write(OUT/name,record);f['receipt']=rel(OUT/name)
for review in scope['assessments']:
 previous=ROOT/review['path'];record=read(previous)
 if review['id'] in ['ASSESS-CAT-001','ASSESS-OWS-001']:
  if 'A-OWS-WORKSPACE-SERVICES' not in review['findingIds']:review['findingIds'].append('A-OWS-WORKSPACE-SERVICES')
 review['remainingFindings']=[f for f in review['remainingFindings'] if f!='A-OWS-WORKSPACE-SERVICES']
 record.update(reference=reference,historicalReview={'path':rel(previous),'sha256':sha(previous)},findingIds=review['findingIds'],remainingFindings=review['remainingFindings'],verification=summary,limitations=limits,currentContractReview='Workspace/global policy237 verified; previous global117/common168 retained. Still partial feature/phase review.')
 p=OUT/previous.name;write(p,record);review.update(path=rel(p),sha256=sha(p))
scope['reference']['provenance']=reference['binding'];write(scope_path,scope)
checkpoint=read(RAW/'checkpoint.json');checkpoint.update(status='SCOPED_WORKSPACE_SERVICES_DEV_VERIFIED',canonical=rel(OUT),gates=gates,referenceLiveExec=None,remaining=['A-OWS-EXCEPTION-PROFILES','Full A-F and external acceptance'])
write(RAW/'checkpoint.json',checkpoint);write(OUT/'checkpoint.json',checkpoint)
print(json.dumps({'qualified':True,'receipts':len(list(OUT.glob('*-receipt.json'))),'inputs':len(inputs),'outputs':len(outputs),'historical':len(historical)}))
