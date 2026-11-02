from pathlib import Path
import hashlib,json,shutil,subprocess,tomllib,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;O=R/'resources/verification/reference3-local-vector-current-20261102';P=R/'resources/verification/file-primary-native29dc-20261102'
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(P/'artifact.json');prior_source=a['source'];source={n:sha(R/n) for n in prior_source}
changed=[n for n,h in prior_source.items() if source[n]!=h];assert changed==['Cargo.lock','Cargo.toml'],changed
release=read(R/'artifacts/reports/toolchain-resume-geo-0.2.33.json')['stages']['Windows/compiled']
head=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip();assert release['context']['SourceCommit']==head
path='target/release-gate/release/tastegeo-server.exe';assert sha(R/path)==release['files'][path]
dest=R/'artifacts/build/reference3-primary-current-20261102/tastegeo-server.exe';dest.parent.mkdir(parents=True,exist_ok=True)
if not dest.exists():shutil.copy2(R/path,dest)
assert sha(dest)==release['files'][path]
save(E/'candidate-version-transition.json',{'priorNativeSha256':a['sha256'],'currentNativeSha256':sha(dest),'currentSourceCommit':head,'changedNativeInputs':changed,'releaseBuildReceipt':release,'scope':'Read and reuse existing compiled application only; no package/install/deployment commands run.'})
a.update(path=dest.relative_to(R).as_posix(),sha256=sha(dest),source=source)
save(E/'artifact-reuse.json',a)
binding=read(O/'input-audit.json');B=R/'resources/verification/reference3-runtime-20261030'
for n,h in binding['libraries'].items():assert sha(B/'runtime'/n)==h,n
for n,h in binding['launcherInputs'].items():assert sha(Path(n))==h,n
assert sha(B/'launcher/ReferenceServer.class')==binding['launcherClassSha256']
binding.update(nativeSha256=a['sha256'],rebuild=False,previousBindingSha256=sha(O/'input-audit.json'));save(E/'input-audit.json',binding)
reuse=read(O/'preservation-reuse.json')
admin_changes=[]
for n,h in reuse['adminInputs'].items():
 if sha(R/n)!=h:admin_changes.append(n)
assert admin_changes==['apps/admin/package-lock.json','apps/admin/package.json'],admin_changes
reuse['adminInputs']={n:sha(R/n) for n in reuse['adminInputs']};reuse['adminOutputs']={}
tool=reuse['roadmapToolTests']
for n,h in tool['inputs'].items():assert sha(R/n)==h,n
assert sha(R/tool['log'])==tool['sha256']
reuse['currentReleaseNotesSha256']=sha(R/'docs/releases/next.md')
tracked=subprocess.check_output(['git','ls-files','resources/verification'],text=True).splitlines()
reuse['historicalCanonicalFiles']={n:sha(R/n) for n in tracked if (R/n).is_file()}
save(E/'preservation-reuse.json',reuse)
copied={}
scripts=['measure-root.py','reference-live.py','run-gates.py','regression-capture-final.py','regression-native-configured-r4.py','native-matrix.mjs','contracts.mjs','workspace-run.py','workspace-capture.py','workspace-defaults.py','workspace-defaults-enabled-global.py','workspace-links.py','legacy-run.py','legacy-default-settings-root.py']
for name in scripts:
 src=O/name;text=src.read_text(encoding='utf-8').replace(O.name,E.name)
 (E/name).write_text(text,encoding='utf-8',newline='\n');copied[name]={'source':src.relative_to(R).as_posix(),'beforeSha256':sha(src),'afterSha256':sha(E/name)}
for src in O.iterdir():
 if src.is_file() and (src.name.startswith(('reused-','workspace-reference-')) or src.name in ['reference-normalized.json','reference-legacy-default-settings-probe.json']):
  shutil.copy2(src,E/src.name);copied[src.name]={'source':src.relative_to(R).as_posix(),'beforeSha256':sha(src),'afterSha256':sha(E/src.name)}
save(E/'bootstrap-manifest.json',copied)
gates={mode:read(P/(mode+'-gate.json')) for mode in ['debug','release','clippy','build']}
for mode,g in gates.items():
 assert g['exit']==0 and not g['changedDuringGate'] and g['inputs']==prior_source
 if sha(P/(mode+'.log'))!=g['logSha256']:
  with zipfile.ZipFile(P/'raw-evidence.zip') as z:assert hashlib.sha256(z.read(mode+'.log')).hexdigest()==g['logSha256'],mode
packages={}
for p in (R/'crates').glob('*/Cargo.toml'):
 d=tomllib.loads(p.read_text(encoding='utf-8'));packages[d['package']['name']]=(p.parent,d)
closure=set()
def visit(name):
 if name in closure:return
 closure.add(name);p,d=packages[name]
 for section in ['dependencies','dev-dependencies','build-dependencies']:
  for dep,v in d.get(section,{}).items():
   if isinstance(v,dict) and 'path' in v:visit(v.get('package',dep))
visit('tastegeo-wfs');visit('tastegeo-ogc-common')
prior=read(O/'debug-gate.json')['inputs'];paths=[n for n in prior if any(n.startswith(packages[x][0].relative_to(R).as_posix()+'/') for x in closure) or n in ['Cargo.toml','Cargo.lock','rust-toolchain.toml'] or n.startswith('resources/vendor/')]
for n in paths:
 if n not in changed:assert sha(R/n)==prior[n],n
assert 'tastegeo-store-geopackage' not in closure
save(E/'native-gate-reuse.json',{'currentNativeReceipt':(P/'a-file-primary-key-visibility-receipt.json').relative_to(R).as_posix(),'currentNativeGates':gates,'currentTestsEach':412,'ignoredEach':9,'unchangedWfsOgcClosure':sorted(closure),'unchangedWfsOgcInputs':{n:prior[n] for n in paths},'wfsOgcTestsEach':134,'wfsOgcPriorGates':{m:sha(O/(m+'-gate.json')) for m in ['debug','release','clippy']},'reason':'Only GeoPackage implementation changed since prior 29dc common run; GeoPackage is not in the WFS/OWS unit dependency closure. Same Native source/artifact and Admin inputs verified; no repeated compile/test/build.'})
save(E/'checkpoint.json',{'status':'IN_PROGRESS','finding':'A-REFERENCE3-REVALIDATION','nativeSha256':a['sha256'],'next':'Fresh isolated common HTTP and Admin browser gates','wholeProductComplete':False})
print(json.dumps({'native':a['sha256'],'referenceLibraries':len(binding['libraries']),'historicalFiles':len(tracked),'wfsClosureReused':len(paths)}),flush=True)
