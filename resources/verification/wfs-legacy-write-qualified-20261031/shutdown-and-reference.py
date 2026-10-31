from pathlib import Path
import json,time,subprocess,hashlib
r=Path.cwd();e=r/'resources/verification/wfs-legacy-write-20261031';old=r/'resources/verification/wfs-global-levels-qualified-20261031'
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
core=json.loads((old/'core-equivalence.json').read_text());runtime=r/'resources/verification/reference3-runtime-20261030/runtime';assert all(sha(runtime/p)==h for p,h in core['libraries'].items())
host=json.loads((old/'launcher-build.json').read_text());assert all(sha(Path(p))==h for p,h in host['inputs'].items())
assert sha(runtime.parent/'launcher/ReferenceServer.class')==host['classSha256']
source=Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver');assert subprocess.check_output(['git','-C',str(source),'rev-parse','HEAD'],text=True).strip()==core['activeSourceCommit']
assert sha(source/'src/web/app/target/geoserver.war')==core['artifactSha256']
(e/'reference-reuse-proof.json').write_text(json.dumps({'activeSourceCommit':core['activeSourceCommit'],'warSha256':core['artifactSha256'],'librariesVerified':len(core['libraries']),'launcherInputsVerified':len(host['inputs']),'classSha256':host['classSha256'],'scope':'Same frozen3.1.0-SNAPSHOT core equivalence; WAR embedded fbf8bbc9 retained. Not extension/community qualification.'},indent=2)+'\n')
for state in ['reference','native-final','native-regression','native-intermediate']:(e/state/'stop').touch()
for n in ['reference-live-shutdown.json','native-final-shutdown.json','native-regression-shutdown.json','native-intermediate-shutdown.json']:
 for _ in range(60):
  if (e/n).exists():break
  time.sleep(.2)
 else:raise RuntimeError('Owned shutdown timeout '+n)
 assert all(json.loads((e/n).read_text()).values()),n
pg=json.loads((e/'database.json').read_text());pgbin=r/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
assert Path(pg['data']).resolve().is_relative_to(e.resolve())
v=subprocess.check_output([str(pgbin/'psql.exe'),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','wfs_owner','-d','postgres','-c','SHOW data_directory'],text=True).strip();assert Path(v).resolve()==Path(pg['data']).resolve()
with (e/'pg-stop.log').open('wb') as log:subprocess.run([str(pgbin/'pg_ctl.exe'),'-D',pg['data'],'-m','fast','-w','stop'],check=True,stdout=log,stderr=subprocess.STDOUT)
(e/'shutdown.json').write_text(json.dumps({'ownedGeoServerExited':True,'ownedNativesExited':True,'ownedClusterStopped':True,'dataAndEvidenceRetained':True,'operationalTargetsChanged':False},indent=2)+'\n')
print('Reference inputs rehashed; all owned services stopped; data retained')
