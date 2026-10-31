from pathlib import Path
import os,subprocess,json,hashlib,shutil
R=Path.cwd();A=R/'apps/admin';E=R/'resources/verification/connection-delete-20261031';node=R/'resources/verification/node-security-20261029/node.exe';dist='.runtime/connection-delete-r2-20261031';files=['tsconfig.json','next-env.d.ts'];before={n:(A/n).read_bytes() for n in files}
for n,b in before.items():(E/(n+'.before')).write_bytes(b)
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG'))};env.update(PATH=str(node.parent)+os.pathsep+env['PATH'],TASTEGEO_DIST_DIR=dist,__NEXT_PROCESSED_ENV='true',NEXT_TELEMETRY_DISABLED='1')
with (E/'build-r5.log').open('wb') as log:p=subprocess.run([str(node),str(A/'node_modules/next/dist/bin/next'),'build'],cwd=A,env=env,stdout=log,stderr=subprocess.STDOUT)
for n,b in before.items():
 current=(A/n).read_bytes()
 if current!=b:
  (E/(n+'.generated')).write_bytes(current)
  if n=='tsconfig.json':
   old=json.loads(b);new=json.loads(current);extra=[x for x in new['include'] if x not in old['include']];new['include']=old['include'];assert new==old and all('connection-delete-r2-20261031' in x for x in extra)
  else:
   import re
   assert re.sub(rb'import ".*?/types/routes.d.ts";',b'',current)==re.sub(rb'import ".*?/types/routes.d.ts";',b'',b)
  (A/n).write_bytes(b)
assert p.returncode==0,'Build failed; inspect build.log';root=A/dist;standalone=root/'standalone';assert (standalone/'server.js').exists();shutil.copyfile(standalone/'server.js',standalone/'server.cjs');shutil.copytree(root/'static',standalone/dist/'static',dirs_exist_ok=True);shutil.copytree(A/'public',standalone/'public',dirs_exist_ok=True)
(E/'build.json').write_text(json.dumps({'buildId':(root/'BUILD_ID').read_text().strip(),'standalone':standalone.relative_to(R).as_posix(),'installerPackage':False,'inputSource':{n:hashlib.sha256((R/n).read_bytes()).hexdigest() for n in ['apps/admin/components/servers/server-manager.tsx','apps/admin/components/servers/server-summary.tsx','apps/admin/components/servers/server-explorer.tsx','apps/admin/lib/servers/response-version.ts']}},indent=2)+'\n');print('Admin development production build PASS')
