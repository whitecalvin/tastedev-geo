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
native=ROOT/'artifacts/build/ows-workspace-services-20261031/final-candidate/tastegeo-server.exe'
native_hash=sha(native);assert native_hash=='fcd924bdea12b9003620127f14dab405b49f068eb2fc3a3c92f4dceccfa1b019'
admin=ROOT/'apps/admin/.runtime/workspace-services-20261031/standalone';admin_id='A-fnb3o5y1O-xV_ei7m4z'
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
for name in ['differential-r4.json','native-configured-r4-results.json','baseline-r4-results.json','native-r4-defaults-comparison.json','native-r4-defaults-enabled-global-comparison.json']:
 d=read(RAW/name);assert d['different']==0 and native_hash in [d.get('nativeSha256'),d.get('exeSha256')]
for name in ['admin-browser-final-results.json','http-final-candidate-results.json']:
 d=read(RAW/name);assert d['pass'] and d['nativeSha256']==native_hash and d['adminBuildId']==admin_id
assert len(read(RAW/'admin-browser-final-results.json')['cases'])==26
for p in RAW.glob('*shutdown.json'):
 assert all(v is True for k,v in read(p).items() if k.startswith('owned') or k=='proxyClosed'),p.name

# Root-only explicit public types. No state/account/cookie/spool directories are copied.
safe_json=[p.name for p in RAW.glob('*.json')]
for p in RAW.iterdir():
 if p.name=='edit.py':continue
 if p.is_file() and (p.suffix in {'.py','.mjs','.log','.zip'} or p.name in safe_json):shutil.copyfile(p,OUT/p.name)
first=RAW/'browser-final/failure.json';shutil.copyfile(first,OUT/'browser-first-attempt.json')
# First attempt is diagnostic only; final26 were all rerun on the final frozen pair.
for folder in ['browser-final','browser-workspace','browser-final-candidate']:
 for p in (RAW/folder).glob('*.png'):shutil.copyfile(p,OUT/(folder+'-'+p.name))
for folder in ['reference-bodies','reference-valid-bodies','native-r4-bodies']:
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
release={n:tests(n) for n in ['release-scope-final.log','release-negotiation-final.log','release-api-r2.log','release-import-r2.log','release-common.log','release-wcs.log']}
assert sum(v['passed'] for v in release.values())==32
assert tests('debug-server-links-final.log')=={'passed':291,'ignored':8}
gates={'status':'SCOPED_WORKSPACE_SERVICES_DEV_VERIFIED','baselineCommit':baseline,'worktreeDirty':True,
 'nativeSha256':native_hash,'adminBuildId':admin_id,'runtime':'24.22.2','runtimeSha256':sha(node),
 'runtimeChecks':{'workspaceBase':237,'independentDefaults':42,'advertisedLinks':3,'workspaceTotal':282,'sourceXmlDefaults':3,'global':117,'baseline':168,'different':0,'modes':126,'lifecycle':6,'http':63,'responseInjectedBrowser':3,'browser':26,'browserReusedSamePair':0,'parallelRequests':40,'extraGroups':10},
 'debug':{'serverFinal':tests('debug-server-links-final.log'),'catalogAndRestFinal':tests('debug-defaults-api-catalog.log'),'wcsFinal':tests('debug-wcs.log'),
 'reuse':'OGC15/WMS70 input bytes unchanged since their full success in debug-resume.log. Final Catalog27+sample1/REST28/WCS10/Server291 are recorded separately; no blended whole-workspace or phase completion count.'},
 'lint':'Full workspace clippy-final.log then final changed Catalog/REST, WCS and Server checks: clippy-defaults-final.log/clippy-wcs-resume.log/clippy-links-final.log. All PASS with retained baseline vendor/cache warnings.',
 'release':{'productionBuild':'release-build-links-final.log PASS; final-candidate','relatedTests':release,'reuse':'Common15 input/dependency bytes unchanged. Earlier Native builds were superseded; final runtime always uses fcd924.'},
 'admin':{'tests':378,'general':374,'server':4,'resume':'373 general passed initially; localhost1 resumed outside restriction; server4 pass. SourceSha-only metadata updates reuse those tests/lint.',
 'lint':'PASS','build':'admin-build-links-final.log PASS with TypeScript; generated TS inputs restored.',
 'artifacts':'huk/jeM intermediate standalone outputs moved into artifacts with complete pre/post hash manifests; same dist cache reused. Latest A-fnb is the runtime-qualified candidate.'},
 'format':{'changed15RustFiles':'PASS','workspace':'Existing unchanged catalog_visibility.rs failure remains; no full workspace fmt pass claim.'},
 'fixtureResumes':['Missing dispatch args and valid COMPLETE import rejection fixed.','Initial237 GeoServer fixture without name caused NPE; diagnostic only.','Default30 request-body aliasing was a capture metadata bug; final30 deep-copies requests; added12 independent conditions.','Native create wrongly cloned global values; corrected observed false/null/0 defaults and abstrct aliases.','That exposed12 WCS empty-description differences; fixed optional validation and preserved title validation.','Global delegation and virtual advertised endpoints corrected, then final full Server Debug and all runtime conditions rerun.','Clippy wildcard/borrow/test-field/assertion failures fixed; no weakened tests.','Admin sandbox connection/CSS worker failures resumed only at failed gates.','Earlier browser checkbox ambiguity reused17 for intermediate pair only; final26 all ran fresh. HTTP fixture SHA missing failed before launch then corrected.'],
 'pending':['A-WFS-GLOBAL-SERVICE-LEVELS: source-level gap; writable-backend runtime assessment required, not a reproduced bypass','A-OWS-EXCEPTION-PROFILES','Full virtual data/alias/WMTS/GWC contracts','Strict i18n188/185 baseline, standalone tracing warning, whole A-F and external acceptance'],
 'packageInstallDeployVersionTagCommit':False}
write(OUT/'gates-final.json',gates)
limits=[
 'Scoped WMS/WFS/WCS enabled/disabled versions/title/abstract/WFS max/level, storage and fallback; not all ServiceInfo fields, global WFS policy or WMTS/GWC.',
 '282=237 REST57/OWS180 selected decisions plus independent-default42 and advertised endpoint follow3. Source XML defaults3 separately measured. No full document/message/RGB or all virtual data/alias parity claim.',
 'Initial237 without name triggered stock NPE; reference.json is diagnostic only. reference-valid.json is base oracle. Use reference-defaults-final.json and reference-defaults-enabled-global.json; earlier30 metadata had aliasing and are superseded.',
 'REST and XML omissions were measured false/empty, WFS null-level/zero-limit; portable creation supplies name/title and explicitly enables/configures the desired policy. Native legacy abstract input remains, GeoServer abstrct is accepted; ambiguous aliases rejected.',
 'Only absent whole local settings inherit global execution. Empty local version list is an override. Global inherited execution is delegated without synthetic restrictions; local level enforcement cannot grant unsupported backend writes/locks.',
 'Advertised addresses retain workspace and configured public prefix; follow tested with capabilities rather than map pixels/data. External proxy must forward virtual service paths.',
 'Final26 browser cases all run on actual Native/GeoServer with final Native fcd924/Admin A-fnb. WMS help is the new UI scenario; WFS/WCS use real HTTP and typed sample tests.',
 'Global WFS reports/accepts BASIC but uses separate backend flags: source-level gap A-WFS-GLOBAL-SERVICE-LEVELS; no live writable-backend bypass claim. Remaining default/legacy/XML/error/alias profiles remain separate.',
 'Frozen3.1.0-SNAPSHOT active43aad8a vs WARfbf8bbc9 core equivalence only; no2.27/extension/community/whole-product promotion.',
 'Final affected-component Debug/Clippy/Release,32 related Release and Admin378/lint/build bound with scoped unchanged gate reuse; no full Release/phase/official acceptance claim.',
 'Existing workspace fmt/i18n/standalone warnings retained;600 old canonical files,242 samples, operational data, drafts/recovery keys/cache preserved. No package/install/deploy/version/tag/commit.'
]
summary={**{k:gates[k] for k in ['status','baselineCommit','worktreeDirty','nativeSha256','adminBuildId']},**gates['runtimeChecks'],'overallComplete':False,'next':'A-WFS-GLOBAL-SERVICE-LEVELS','limits':limits}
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
 if p.is_file() and not p.name.endswith('-receipt.json') and not p.name.startswith('assess-') and p.name not in {'checkpoint.json','final-audit.json','roadmap-generate-final.log','roadmap-check-final.log'}:outputs[rel(p)]=sha(p)
guide=ROOT/'resources/guides/ows-workspace-services-20261031/README.ko.md';outputs[rel(guide)]=sha(guide)
write(OUT/'candidate-binding.json',{'inputs':inputs,'changedSincePrior':changed,'newFiles':sorted(set(inputs)-set(old['inputs'])),'oldOutputsVerified':len(old['outputs']),'nativeSha256':native_hash,'adminBuildId':admin_id,'compiledAdminInputs':'Fresh build/lint/tests; documentation rebound without recompilation. Historical outputs preserved, not claimed as current build.'})
outputs[rel(OUT/'candidate-binding.json')]=sha(OUT/'candidate-binding.json')
reference=old['reference'].copy();reference.update(binding=rel(OUT/'core-equivalence.json'),bindingSha256=sha(OUT/'core-equivalence.json'))
names={g['name'] for g in old['gates'] if g['exit']==0}
receipt_gates=[{'name':n,'exit':0,'evidence':'gates-final.json; final pair runtime, source-scoped successful gate reuse'} for n in sorted(names)]
receipt_gates.append({'name':'native-format-workspace','exit':1,'reason':'Unchanged catalog_visibility.rs baseline'})
for f in scope['findings']:
 if not f.get('receipt') and f['id']!='A-OWS-WORKSPACE-SERVICES':continue
 previous=(OLD/Path(f['receipt']).name) if f.get('receipt') else None
 if previous is not None and not previous.is_file():previous=None
 if f['id']=='A-OWS-WORKSPACE-SERVICES':previous=RAW/'intermediate-qualified/a-ows-workspace-services-receipt.json'
 name=previous.name if previous else 'a-ows-workspace-services-receipt.json'
 record={'schemaVersion':1,'findingId':f['id'],'baseline':baseline,'reference':reference,'inputs':inputs,'outputs':outputs,'gates':receipt_gates,
         'nativeSha256':native_hash,'adminBuildId':admin_id,'runtime':'24.22.2','runtimeSha256':sha(node),'provenance':summary,'scope':limits,
         'reusedFrom':{'path':rel(previous),'sha256':sha(previous),'changedInputs':changed} if previous else {'new':True}}
 write(OUT/name,record);f['receipt']=rel(OUT/name)
for review in scope['assessments']:
 previous=OLD/Path(review['path']).name;record=read(previous)
 if review['id'] in ['ASSESS-CAT-001','ASSESS-OWS-001']:
  if 'A-OWS-WORKSPACE-SERVICES' not in review['findingIds']:review['findingIds'].append('A-OWS-WORKSPACE-SERVICES')
 review['remainingFindings']=[f for f in review['remainingFindings'] if f!='A-OWS-WORKSPACE-SERVICES']
 record.update(reference=reference,historicalReview={'path':rel(previous),'sha256':sha(previous)},findingIds=review['findingIds'],remainingFindings=review['remainingFindings'],verification=summary,limitations=limits,currentContractReview='Workspace282/source3 and final same-pair UI/HTTP verified; prior global117/common168 retained. Global WFS level source finding and exception profiles remain. Partial feature/phase review.')
 p=OUT/previous.name;write(p,record);review.update(path=rel(p),sha256=sha(p))
scope['reference']['provenance']=reference['binding'];write(scope_path,scope)
checkpoint=read(RAW/'checkpoint.json');checkpoint.update(status='SCOPED_WORKSPACE_SERVICES_DEV_VERIFIED',canonical=rel(OUT),gates=gates,referenceLiveExec=None,remaining=['A-WFS-GLOBAL-SERVICE-LEVELS','A-OWS-EXCEPTION-PROFILES','Full A-F and external acceptance'])
write(RAW/'checkpoint.json',checkpoint);write(OUT/'checkpoint.json',checkpoint)
print(json.dumps({'qualified':True,'receipts':len(list(OUT.glob('*-receipt.json'))),'inputs':len(inputs),'outputs':len(outputs),'historical':len(historical)}))
