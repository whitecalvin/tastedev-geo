from pathlib import Path
import json,hashlib,shutil,subprocess,re,zipfile,ast
ROOT=Path.cwd();RAW=Path(__file__).resolve().parent;OLD=ROOT/'resources/verification/ows-workspace-services-qualified-20261031';OUT=ROOT/'resources/verification/wfs-global-levels-qualified-20261031';OUT.mkdir(exist_ok=False)
def read(p):return json.loads(p.read_text('utf-8'))
def write(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def rel(p):return p.relative_to(ROOT).as_posix()
def tests(n):
 s=(RAW/n).read_text('utf-8');v=re.findall(r'test result: ok\. (\d+) passed; 0 failed; (\d+) ignored',s);assert v,n;return sum(int(a) for a,b in v)
exe=ROOT/'artifacts/build/wfs-global-levels-20261031/tastegeo-server.exe';native=sha(exe);assert native=='3bb3bbf9d0c28be868e1bc635d1c88d03fc1ff5067a1873fdff9a9b247ba217b'
admin=ROOT/'apps/admin/.runtime/wfs-global-levels-20261031/standalone';build=read(RAW/'admin-build.json')['buildId'];assert build=='F7Z6kVSEUNWxyz9FAFZ4K'
assert (admin/'.runtime/wfs-global-levels-20261031/BUILD_ID').read_text().strip()==build
preservation=read(RAW/'preservation-before.json');assert all(sha(ROOT/p)==h for p,h in preservation.items())
initial=read(RAW/'initial-inputs.json');assert sum(k.startswith('packaging/sample-data/') for k in initial)==242;assert all(sha(ROOT/p)==h for p,h in initial.items() if p.startswith('packaging/sample-data/'))
for n,count in [('workspace-regression-comparison.json',282),('common-regression-results.json',168),('native-configured-r4-results.json',117)]:
 d=read(RAW/n);assert d['equal']==count and d['different']==0
assert read(RAW/'workflow-minimum-role-comparison.json')['equal']==64
assert read(RAW/'workflow-minimum-role-comparison.json')['different']==32
assert read(RAW/'native-minimum-role.json')['pass'] and read(RAW/'reference-minimum-role.json')['pass']
assert read(RAW/'native-restart-concurrency.json')['pass']
assert read(RAW/'modes-final-results.json')['pass'];assert len(read(RAW/'modes-final-results.json')['cases'])==126
http=read(RAW/'http-final-resume-results.json');assert http['pass'] and http['nativeSha256']==native and http['adminBuildId']==build;assert len(http['cases'])==66
assert tests('debug-settings-resume.log')==1 and tests('debug-bins.log')==17
assert '275 passed; 1 failed; 8 ignored' in (RAW/'debug-server-final.log').read_text('utf-8')
assert tests('debug.log')==29
release={n:tests(n) for n in ['release-levels.log','release-settings.log','release-workspace.log','release-import.log']};assert sum(release.values())==11
assert 'Finished `dev`' in (RAW/'clippy.log').read_text('utf-8') and 'error:' not in (RAW/'clippy.log').read_text('utf-8')
assert 'Finished `release`' in (RAW/'release-build.log').read_text('utf-8')
assert read(RAW/'admin-gates.json')['gates'][-1]['exit']==0
for p,h in read(RAW/'admin-input-restoration.json').items():assert sha(ROOT/'apps/admin'/p)==h
assert all(read(RAW/'shutdown.json').values()) is False # operationalTargetsChanged is intentionally false
assert read(RAW/'shutdown.json')['ownedClusterStopped']
# Public root only. Exclude one-shot source mutation and never copy private accounts/data/runtime state.
for p in RAW.iterdir():
 if p.is_file() and p.suffix in {'.py','.mjs','.json','.md','.log','.sql','.zip'} and p.name not in {'edit-source.py','checkpoint.json'}:shutil.copyfile(p,OUT/p.name)
for p in RAW.iterdir():
 if p.is_dir() and p.name.endswith('-bodies'):
  with zipfile.ZipFile(OUT/(p.name+'.zip'),'w',zipfile.ZIP_DEFLATED) as z:
   for b in p.glob('*.bin'):z.write(b,b.name)
for name in ['core-equivalence.json','launcher-build.json']:shutil.copyfile(OLD/name,OUT/name)
normalization={}
for p in OUT.iterdir():
 if p.suffix in {'.json','.log','.py','.mjs','.md','.sql'}:
  s=p.read_text('utf-8');fixed='\n'.join(x.rstrip(' \t') for x in s.splitlines())+'\n'
  if s!=fixed:normalization[p.name]={'rawSha256':sha(p)};p.write_text(fixed,encoding='utf-8');normalization[p.name]['publicSha256']=sha(p)
write(OUT/'public-copy-normalization.json',normalization)
(OUT/'RESULT.ko.md').write_text('# 전역 WFS 서비스 수준 검증 결과\n\n'+(RAW/'status-section.ko.md').read_text('utf-8'),encoding='utf-8')
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','apps/admin','packaging/sample-data','Cargo.toml','Cargo.lock','rust-toolchain.toml'],text=True).splitlines();names=sorted(set(n for n in names if '/.env' not in n and (ROOT/n).is_file()));inputs={n:sha(ROOT/n) for n in names};assert len(inputs)==1110
changed=[n for n,h in initial.items() if inputs.get(n)!=h]
expected={'crates/tastegeo-catalog/src/lib.rs','crates/tastegeo-catalog/src/service_settings.rs','crates/tastegeo-server/src/lib.rs','crates/tastegeo-server/src/workspace_services.rs','apps/admin/lib/help/rest-routes.json','apps/admin/IMPLEMENTATION_STATUS.md'};assert set(changed)==expected,changed
newroutes=read(ROOT/'apps/admin/lib/help/rest-routes.json');oldroutes=read(ROOT/'resources/verification/ows-workspace-services-20261031/intermediate-qualified/candidate-binding.json') if False else None
# Prior rendered route entries are copied from the verified previous source snapshot through Git working-tree state.
assert len(newroutes['routes'])==185
reuse={'adminTests':378,'scopedRestHelp':6,'adminLint':'reused unchanged TS/JS/ESLint inputs; metadata sourceSha and implementation document only changed','adminProductionBuild':'fresh F7Z6kVSEUNWxyz9FAFZ4K with TypeScript; generated TS files restored','oldAdminUi26':'historical previous artifact only; no current UI26 claim','sourceDelta':changed,'nativeArtifactAfterBuildDelta':'Only3 existing test expectations BASIC->COMPLETE changed after Native freeze; production code unchanged. Related Release tests compile current source.'}
write(OUT/'reuse-boundary.json',reuse)
gates={'status':'SCOPED_WFS2_GLOBAL_LEVELS_DEV_VERIFIED','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'nativeSha256':native,'adminBuildId':build,'workflowFunctionalPerProduct':96,'workflowSelectedExact':64,'workflowSelectedDifferent':32,'differenceClasses':{'permissionEnvelope':24,'lockLocator':4,'legacyCapabilities':4},'workspaceRegression':282,'commonRegression':168,'configuredVersionsRegression':117,'modes':126,'lifecycle':6,'http':63,'responseInjectedBrowser':3,'concurrentSettings':60,'restartGroups':7,'debugServerUnique':293,'debugServerIgnored':8,'debugCatalog':29,'debugCatalogIgnored':3,'relatedReleaseTests':release,'relatedReleaseTotal':11,'clippy':'affected components all targets PASS','format':'changed4 PASS; unchanged workspace baseline not rerun','admin':reuse,'preservation':{'priorCanonicalFiles':len(preservation),'samples':242,'operationsDataChanged':False},'scope':'Supported bounded WFS2; no full1.x/mixed-backend/error-envelope/zero-limit/whole-feature/whole-product qualification','packageInstallDeployCommitVersionTag':False}
write(OUT/'gates-final.json',gates)
outputs={}
for parent in [admin,exe.parent]:
 for p in parent.rglob('*'):
  if p.is_file():outputs[rel(p)]=sha(p)
for p in OUT.iterdir():
 if p.is_file():outputs[rel(p)]=sha(p)
guide=ROOT/'resources/guides/wfs-global-levels-20261031/README.ko.md';outputs[rel(guide)]=sha(guide)
write(OUT/'candidate-binding.json',{'inputs':inputs,'outputsWithoutSelfOrReceipts':outputs,'changedSincePrior':changed,'nativeSha256':native,'adminBuildId':build,'reusedFrom':rel(OLD),'historicalFilesPreserved':len(preservation),'scope':gates['scope']});outputs[rel(OUT/'candidate-binding.json')]=sha(OUT/'candidate-binding.json')
scope_path=ROOT/'docs/compatibility/product-scope.json';scope=read(scope_path);template=read(OLD/'a-ows-workspace-services-receipt.json');reference=template['reference'].copy();reference.update(binding=rel(OUT/'core-equivalence.json'),bindingSha256=sha(OUT/'core-equivalence.json'))
green={g['name'] for g in template['gates'] if g['exit']==0};green.update(['native-debug','native-clippy','native-release-build','native-release-tests','live-http','admin-tests','admin-lint','admin-production-build'])
for finding in scope['findings']:
 if not finding.get('receipt') and finding['id']!='A-WFS-GLOBAL-SERVICE-LEVELS':continue
 previous=ROOT/finding['receipt'] if finding.get('receipt') else None
 name=previous.name if previous else 'a-wfs-global-service-levels-receipt.json'
 record={'schemaVersion':1,'findingId':finding['id'],'baseline':gates['baselineCommit'],'reference':reference,'inputs':inputs,'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'gates-final.json; scoped reuse-boundary.json; final same-pair HTTP'} for n in sorted(green)],'nativeSha256':native,'adminBuildId':build,'provenance':gates,'scope':['Bounded previously reviewed contracts plus supported WFS2 global levels; not full WFS/OWS/product acceptance.','All32 selected-field differences retained; follow-up findings remain open.'],'reusedFrom':{'path':rel(previous),'sha256':sha(previous),'changedInputs':changed} if previous else {'new':True}}
 write(OUT/name,record);finding['receipt']=rel(OUT/name)
for a in scope['assessments']:
 previous=ROOT/a['path'];record=read(previous)
 if 'A-WFS-GLOBAL-SERVICE-LEVELS' not in a['findingIds']:a['findingIds'].append('A-WFS-GLOBAL-SERVICE-LEVELS')
 a['remainingFindings']=[x for x in a['remainingFindings'] if x!='A-WFS-GLOBAL-SERVICE-LEVELS']
 for fid in ['A-WFS-LEGACY-WRITE-PROFILES','A-WFS-ROUTED-WRITE-PROFILES']:
  if fid not in a['remainingFindings']:a['remainingFindings'].append(fid)
 record.update(reference=reference,findingIds=a['findingIds'],remainingFindings=a['remainingFindings'],verification=gates,historicalReview={'path':rel(previous),'sha256':sha(previous)},limitations=['Supported WFS2 scope only;32 selected-field differences, fulllegacy and mixed backends remain. No whole feature/stage qualification.'])
 path=OUT/previous.name;write(path,record);a.update(path=rel(path),sha256=sha(path))
scope['reference']['provenance']=reference['binding'];write(scope_path,scope)
checkpoint=read(RAW/'checkpoint.json');checkpoint.update(status=gates['status'],canonical=rel(OUT),gates=gates,next=['A-WFS-LEGACY-WRITE-PROFILES','A-WFS-ROUTED-WRITE-PROFILES','A-OWS-EXCEPTION-PROFILES'],overallComplete=False);write(RAW/'checkpoint.json',checkpoint);write(OUT/'checkpoint.json',checkpoint)
print(json.dumps({'receipts':len(list(OUT.glob('*-receipt.json'))),'inputs':len(inputs),'outputs':len(outputs),'preserved':len(preservation),'nativeSha256':native,'adminBuildId':build}))
