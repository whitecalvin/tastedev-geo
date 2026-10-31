from pathlib import Path
import hashlib,json,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;BASE=R/'resources/verification/reference3-runtime-20261030';d=json.loads((E/'core-equivalence.json').read_text());SRC=Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver');sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert sha(SRC/'src/web/app/target/geoserver.war')==d['artifactSha256']
for n,h in d['libraries'].items():assert sha(BASE/'runtime'/n)==h,n
trees={}
for name,h in d['coreTreeObjects'].items():
 for commit in [d['activeSourceCommit'],d['artifactRevision']]:
  x=subprocess.check_output(['git','-C',str(SRC),'rev-parse',commit+':'+name],text=True).strip();assert x==h,(name,commit)
 trees[name]=h
launcher=json.loads((BASE/'launcher-build.json').read_text());assert all(sha(Path(n))==h for n,h in launcher['inputs'].items());assert sha(BASE/'launcher/ReferenceServer.class')==launcher['classSha256']
artifact=json.loads((E/'artifact-reuse.json').read_text());assert sha(R/artifact['path'])==artifact['sha256'];assert all(sha(R/n)==h for n,h in artifact['source'].items())
old=R/'resources/verification/ows-exception-profiles-qualified-20261031';fixtures={}
for p in E.iterdir():
 if p.is_file() and (p.name.startswith('reused-') or p.name in ['reference-normalized.json','reference-unused-namespace-probe.json']):
  assert sha(p)==sha(old/p.name);fixtures[p.name]=sha(p)
record={'nativeSha256':artifact['sha256'],'nativeCompiledInputsUnchanged':True,'sourceVersion':d['version'],'sourceCommit':d['activeSourceCommit'],'runtimeRevision':d['artifactRevision'],'warSha256':d['artifactSha256'],'libraries':d['libraries'],'coreTreeObjects':trees,'launcherInputs':launcher['inputs'],'launcherClassSha256':launcher['classSha256'],'oracleFiles':fixtures,'boundary':d['policy'],'excluded':d['excluded'],'rebuild':False}
(E/'input-audit.json').write_text(json.dumps(record,indent=2)+'\n');print('Current Native inputs, WAR,297 libraries,15 launcher inputs and frozen core trees verified; no rebuild.',flush=True)
