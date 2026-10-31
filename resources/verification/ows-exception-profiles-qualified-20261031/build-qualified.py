from pathlib import Path
import hashlib,json,subprocess,os,shutil
R=Path.cwd();E=R/'resources/verification/ows-exception-profiles-20261031';env=dict(os.environ,CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='2');files=json.loads((E/'third-artifact.json').read_text())['source'];snap=lambda:{n:hashlib.sha256((R/n).read_bytes()).hexdigest() for n in files};before=snap();(E/'qualified-build-start.json').write_text(json.dumps(before,indent=2)+'\n')
with (E/'release-build-qualified.log').open('wb') as log:p=subprocess.run(['cargo','build','--release','-p','tastegeo-server','--bin','tastegeo-server'],env=env,stdout=log,stderr=subprocess.STDOUT)
assert p.returncode==0;assert snap()==before,'Source changed during build';dest=R/'artifacts/build/ows-exception-profiles-20261031/qualified-candidate';dest.mkdir(exist_ok=False)
for ext in ['exe','pdb']:
 p=R/('target/release-gate/release/tastegeo-server.'+ext)
 if p.exists():shutil.copy2(p,dest/p.name)
(E/'final-artifact.json').write_text(json.dumps({'path':(dest/'tastegeo-server.exe').relative_to(R).as_posix(),'sha256':hashlib.sha256((dest/'tastegeo-server.exe').read_bytes()).hexdigest(),'source':before,'sourceStableThroughoutBuild':True,'package':False},indent=2)+'\n');print('Qualified artifact frozen with start/end source proof')
