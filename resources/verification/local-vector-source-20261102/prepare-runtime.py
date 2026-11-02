from pathlib import Path
import hashlib,json,shutil,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;Q=R/'resources/verification/postgis-primary-native0784-20261101'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
def save(p,x):p.write_text(json.dumps(x,indent=2)+'\n',encoding='utf-8',newline='\n')
g=read(E/'schema-build-gate.json');assert g['exit']==0 and not g['changedDuringGate']
for n,h in g['inputs'].items():assert sha(R/n)==h,n
source=R/'target/release-gate/release/tastegeo-server.exe';dest=R/'artifacts/build/local-vector-source-schema-20261102/tastegeo-server.exe'
assert sha(source)==g['artifact']['sha256']
if dest.exists():assert sha(dest)==g['artifact']['sha256']
else:dest.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(source,dest)
assert sha(source)==sha(dest)
save(E/'artifact.json',{'path':dest.relative_to(R).as_posix(),'sha256':sha(dest),'source':g['inputs'],'scope':'Current development executable; original Native0784 retained; no package/install/deployment.'})
binding=read(Q/'input-audit.json');B=R/'resources/verification/reference3-runtime-20261030'
for n,h in binding['libraries'].items():assert sha(B/'runtime'/n)==h,n
for n,h in binding['launcherInputs'].items():assert sha(Path(n))==h,n
assert sha(B/'launcher/ReferenceServer.class')==binding['launcherClassSha256']
SRC=Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver')
assert sha(SRC/'src/web/app/target/geoserver.war')==binding['warSha256']
for name,h in binding['coreTreeObjects'].items():
 for commit in [binding['sourceCommit'],binding['runtimeRevision']]:
  assert subprocess.check_output(['git','-C',str(SRC),'rev-parse',commit+':'+name],text=True).strip()==h
binding.update(nativeSha256=sha(dest),nativeCompiledInputsUnchanged=True,rebuild=True,previousBindingSha256=sha(Q/'input-audit.json'))
save(E/'input-audit.json',binding)
text=(Q/'reference-live.py').read_text(encoding='utf-8').replace('postgis-primary-native0784-20261101','local-vector-source-20261102')
if (E/'reference-live.py').exists():assert (E/'reference-live.py').read_text(encoding='utf-8')==text
else:(E/'reference-live.py').write_text(text,encoding='utf-8',newline='\n')
reuse=read(Q/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,n
for folder in [Q,R/'resources/verification/reference3-vector-current-20261101',R/'resources/verification/store002-20261101']:
 for p in folder.iterdir():
  if p.is_file():reuse['historicalCanonicalFiles'][p.relative_to(R).as_posix()]=sha(p)
reuse['previousReleaseNotesSha256']=reuse.pop('releaseNotesUnchangedSha256')
reuse['currentReleaseNotesSha256']=sha(R/'docs/releases/next.md')
reuse['releaseNotesReason']='Only current source lifecycle fix added in all25 existing language sections; former notes retained.'
save(E/'preservation-reuse.json',reuse)
print('Current artifact/pinned3.x runtime and historical/Admin inputs verified:',sha(dest),flush=True)
