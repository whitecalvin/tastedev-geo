from pathlib import Path
import json,time,subprocess,hashlib
r=Path.cwd();e=r/'resources/verification/wfs-routed-write-20261031';old=r/'resources/verification/wfs-global-levels-qualified-20261031'
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
core=json.loads((old/'core-equivalence.json').read_text());runtime=r/'resources/verification/reference3-runtime-20261030/runtime';assert all(sha(runtime/p)==h for p,h in core['libraries'].items())
host=json.loads((old/'launcher-build.json').read_text());assert all(sha(Path(p))==h for p,h in host['inputs'].items())
assert sha(runtime.parent/'launcher/ReferenceServer.class')==host['classSha256']
source=Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver');assert subprocess.check_output(['git','-C',str(source),'rev-parse','HEAD'],text=True).strip()==core['activeSourceCommit']
assert sha(source/'src/web/app/target/geoserver.war')==core['artifactSha256']
(e/'reference-reuse-proof.json').write_text(json.dumps({'activeSourceCommit':core['activeSourceCommit'],'warSha256':core['artifactSha256'],'librariesVerified':len(core['libraries']),'launcherInputsVerified':len(host['inputs']),'classSha256':host['classSha256'],'scope':'Same frozen3.1.0-SNAPSHOT core equivalence; WAR embedded fbf8bbc9 retained. Not extension/community qualification.'},indent=2)+'\n')
(e/'reference/stop').touch()
for _ in range(100):
 if (e/'reference-live-shutdown.json').exists():break
 time.sleep(.2)
else:raise RuntimeError('Owned reference shutdown timeout')
assert json.loads((e/'reference-live-shutdown.json').read_text())['ownedReferenceExited']
print('Reference runtime inputs rehashed; owned reference stopped; data retained')
