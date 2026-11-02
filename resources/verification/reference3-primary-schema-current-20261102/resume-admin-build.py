from pathlib import Path
import hashlib,json,os,shutil,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;A=R/'artifacts/build/reference3-primary-admin-20261102/app';sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
records=json.loads((E/'admin-build-progress.json').read_text());assert [x['exit'] for x in records]==[0,0,0,1]
shutil.copy2(E/'admin-build.log',E/'admin-build-attempt1-junction.log')
node=R/'resources/verification/node-security-20261029/node.exe';dist='.runtime/reference3-primary-current-20261102';tmp=E/'private-tmp/admin-build'
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG','NEXT_'))};env.update(PATH=str(node.parent)+os.pathsep+env['PATH'],TASTEGEO_DIST_DIR=dist,__NEXT_PROCESSED_ENV='true',NEXT_TELEMETRY_DISABLED='1',TEMP=str(tmp),TMP=str(tmp),TMPDIR=str(tmp))
names=subprocess.check_output(['git','ls-files','apps/admin'],text=True).splitlines();inputs={n:sha(R/n) for n in names if (R/n).is_file() and not Path(n).name.startswith('.env')}
start=time.monotonic()
with (E/'admin-build.log').open('wb') as log:p=subprocess.run([str(node),str(A/'node_modules/next/dist/bin/next'),'build','--webpack'],cwd=A,env=env,stdout=log,stderr=subprocess.STDOUT)
records.append({'name':'build-webpack','exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':sha(E/'admin-build.log'),'reason':'Turbopack rejects the isolated node_modules junction outside its filesystem root; only failed build resumed with supported webpack compiler.'});(E/'admin-build-progress.json').write_text(json.dumps(records,indent=2)+'\n',encoding='utf-8');assert p.returncode==0
root=A/dist;standalone=root/'standalone';shutil.copy2(standalone/'server.js',standalone/'server.cjs');shutil.copytree(root/'static',standalone/dist/'static',dirs_exist_ok=True);shutil.copytree(A/'public',standalone/'public',dirs_exist_ok=True)
for n,h in inputs.items():assert sha(R/n)==h,n
outputs={p.relative_to(R).as_posix():sha(p) for p in root.rglob('*') if p.is_file()}
(E/'admin-build.json').write_text(json.dumps({'version':'0.2.33','buildId':(root/'BUILD_ID').read_text().strip(),'standalone':standalone.relative_to(R).as_posix(),'inputs':inputs,'outputs':outputs,'gates':records,'originalAppUnchanged':True,'installerPackage':False},indent=2)+'\n',encoding='utf-8')
text=(E/'contracts.mjs').read_text(encoding='utf-8');text=text.replace("join(repo,'apps/admin/.runtime',phase==='before'?'product-completion-20261030':'postgis-lifecycle-20261031','standalone')",'join(repo,'+json.dumps(standalone.relative_to(R).as_posix())+')');text=text.replace("join(repo,'apps/admin/.runtime/postgis-lifecycle-20261031/BUILD_ID')",'join(repo,'+json.dumps((root/'BUILD_ID').relative_to(R).as_posix())+')');(E/'contracts.mjs').write_text(text,encoding='utf-8',newline='\n');print('Current Admin build PASS; prior380 tests/lint reused.',flush=True)
