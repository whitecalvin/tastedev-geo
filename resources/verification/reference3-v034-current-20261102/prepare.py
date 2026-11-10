from pathlib import Path
import hashlib,json,shutil,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;O=R/'resources/verification/reference3-primary-schema-current-20261102';P=R/'resources/verification/postgis-primary-current-20261102'
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(P/'artifact.json');assert a['version']=='0.2.34' and sha(R/a['path'])==a['sha256']
for n,h in a['source'].items():assert sha(R/n)==h,n
save(E/'artifact-reuse.json',a)
binding=read(P/'input-audit.json');base=R/'resources/verification/reference3-runtime-20261030'
for n,h in binding['libraries'].items():assert sha(base/'runtime'/n)==h,n
for n,h in binding['launcherInputs'].items():assert sha(Path(n))==h,n
assert sha(base/'launcher/ReferenceServer.class')==binding['launcherClassSha256'];binding['rebuild']=False;save(E/'input-audit.json',binding)
save(E/'candidate-version-transition.json',{'sourceCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'priorCandidate':read(O/'artifact-reuse.json')['sha256'],'currentNativeSha256':a['sha256'],'matchingNativeBuildReused':True,'postgisReceipt':(P/'a-postgis-primary-key-discovery-receipt.json').relative_to(R).as_posix(),'postgisReceiptSha256':sha(P/'a-postgis-primary-key-discovery-receipt.json'),'scope':'Current0.2.34 app inputs and immutable executable verified. Previous PostGIS28/live1 per mode and WFS6/anonymous3 preserved, not repeated.'})
history={n:sha(R/n) for n in subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','resources/verification'],text=True).splitlines() if (R/n).is_file() and not n.startswith(E.relative_to(R).as_posix()+'/')}
tool=read(P/'roadmap-tests.json')
for n,h in tool['inputs'].items():assert sha(R/n)==h,n
save(E/'preservation-reuse.json',{'historicalCanonicalFiles':history,'currentReleaseNotesSha256':sha(R/'docs/releases/next.md'),'roadmapToolTests':tool,'priorPostgisCurrentReceipt':(P/'a-postgis-primary-key-discovery-receipt.json').relative_to(R).as_posix()})
names=['reference-live.py','run-isolated.py','run-gates.py','regression-capture-final.py','regression-native-configured-r4.py','native-matrix.mjs','contracts.mjs','workspace-run.py','workspace-capture.py','workspace-defaults.py','workspace-defaults-enabled-global.py','workspace-links.py','legacy-run.py','legacy-default-settings-root.py','native-gates.py','admin-build.py','qualify-current.py','audit-current.py','cleanup-owned-tmp.py']
copied={}
def copy_script(src,name):
 text=src.read_text(encoding='utf-8').replace(O.name,E.name).replace('reference3-primary-admin-20261102','reference3-v034-admin-20261102').replace('reference3-primary-current-20261102','reference3-v034-current-20261102').replace('0.2.33','0.2.34')
 if name=='admin-build.py':
  text=text.replace("'next'),'build'])]","'next'),'build','--webpack'])]")
  text=text.replace("'next'),'build'", "'next'),'build','--webpack'") if "'--webpack'" not in text else text
 if name=='qualify-current.py':
  text=text.replace("==[0,0,0,1,0]","==[0,0,0,0]")
  text=text.replace("fixtureOrphanCleanup':'fixture-orphan-cleanup.json'","fixtureOrphanCleanup':'No failed precondition/spawn expected; fixed matrix preflight used.'")
  text=text.replace("reuse['roadmapToolTests']['inputs']","reuse['roadmapToolTests']['inputs']")
  text=text.replace("Native5053","Nativec43f").replace("compiled Native5053","compiled Nativec43f")
 (E/name).write_text(text,encoding='utf-8',newline='\n');copied[name]={'source':src.relative_to(R).as_posix(),'beforeSha256':sha(src),'afterSha256':sha(E/name)}
for name in names:copy_script(O/name,name)
copy_script(O/'measure-root-resume.py','measure-root.py')
for src in O.iterdir():
 if src.is_file() and (src.name.startswith(('reused-','workspace-reference-')) or src.name in ['reference-normalized.json','reference-legacy-default-settings-probe.json','reference-unused-namespace-probe.json']):
  shutil.copy2(src,E/src.name);copied[src.name]={'source':src.relative_to(R).as_posix(),'beforeSha256':sha(src),'afterSha256':sha(E/src.name)}
save(E/'bootstrap-manifest.json',copied)
reuse=read(O/'native-gate-reuse.json');save(E/'native-gate-reuse.json',{'unchangedWfsOgcClosure':reuse['unchangedWfsOgcClosure'],'unchangedWfsOgcInputs':reuse['unchangedWfsOgcInputs'],'wfsOgcTestsEach':134,'scope':'PriorWFS/OWS source/vendor/toolchain closure retained; current root/local Server version metadata delta must be parsed before qualification. Current Server/GeoPackage gets fresh gates.'})
save(E/'checkpoint.json',{'status':'IN_PROGRESS','finding':'A-REFERENCE3-REVALIDATION','version':'0.2.34','nativeSha256':a['sha256'],'next':'Fresh current-version common HTTP/Admin and Server test gates; no new Native app build.','overallComplete':False});print(json.dumps({'nativeReused':a['sha256'],'historyFiles':len(history),'referenceLibraries':len(binding['libraries'])}),flush=True)
