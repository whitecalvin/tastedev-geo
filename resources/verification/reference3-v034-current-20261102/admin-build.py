from pathlib import Path
import hashlib,json,os,shutil,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;A=R/'artifacts/build/reference3-v034-admin-20261102/app';A.mkdir(parents=True,exist_ok=True)
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
names=subprocess.check_output(['git','ls-files','apps/admin'],text=True).splitlines();inputs={}
for name in names:
 p=R/name
 if not p.is_file() or p.name.startswith('.env'):continue
 dest=A/p.relative_to(R/'apps/admin');dest.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(p,dest);inputs[name]=sha(p)
if not (A/'node_modules').exists():subprocess.run(['C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe','-NoProfile','-Command',f"New-Item -ItemType Junction -Path '{A/'node_modules'}' -Target '{R/'apps/admin/node_modules'}' | Out-Null"],check=True,creationflags=subprocess.CREATE_NO_WINDOW)
node=R/'resources/verification/node-security-20261029/node.exe';dist='.runtime/reference3-v034-current-20261102';tmp=E/'private-tmp/admin-build';tmp.mkdir(parents=True,exist_ok=True)
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG','NEXT_'))};env.update(PATH=str(node.parent)+os.pathsep+env['PATH'],TASTEGEO_DIST_DIR=dist,__NEXT_PROCESSED_ENV='true',NEXT_TELEMETRY_DISABLED='1',TEMP=str(tmp),TMP=str(tmp),TMPDIR=str(tmp))
commands=[('test',[str(node),'--import','tsx','--test',*map(str,(A/'tests').glob('*.test.ts'))]),('server-test',[str(node),'--conditions=react-server','--import','tsx','--test',*map(str,(A/'tests/server').glob('*.test.ts'))]),('lint',[str(node),str(A/'node_modules/eslint/bin/eslint.js'),'.','--ignore-pattern','.runtime','--ignore-pattern','.next','--ignore-pattern','.next-verify','--ignore-pattern','.next-e2e','--ignore-pattern','test-results','--ignore-pattern','playwright-report']),('build',[str(node),str(A/'node_modules/next/dist/bin/next'),'build','--webpack'])]
records=[]
for name,args in commands:
 start=time.monotonic()
 with (E/('admin-'+name+'.log')).open('wb') as log:p=subprocess.run(args,cwd=A,env=env,stdout=log,stderr=subprocess.STDOUT)
 records.append({'name':name,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':sha(E/('admin-'+name+'.log'))})
 (E/'admin-build-progress.json').write_text(json.dumps(records,indent=2)+'\n',encoding='utf-8',newline='\n');print('Admin '+name+' '+str(p.returncode),flush=True);assert p.returncode==0,name
root=A/dist;standalone=root/'standalone';shutil.copy2(standalone/'server.js',standalone/'server.cjs');shutil.copytree(root/'static',standalone/dist/'static',dirs_exist_ok=True);shutil.copytree(A/'public',standalone/'public',dirs_exist_ok=True)
for n,h in inputs.items():assert sha(R/n)==h,n
outputs={p.relative_to(R).as_posix():sha(p) for p in root.rglob('*') if p.is_file()}
(E/'admin-build.json').write_text(json.dumps({'version':'0.2.34','buildId':(root/'BUILD_ID').read_text().strip(),'standalone':standalone.relative_to(R).as_posix(),'inputs':inputs,'outputs':outputs,'gates':records,'originalAppUnchanged':True,'installerPackage':False},indent=2)+'\n',encoding='utf-8',newline='\n')
text=(E/'contracts.mjs').read_text(encoding='utf-8');text=text.replace("join(repo,'apps/admin/.runtime',phase==='before'?'product-completion-20261030':'postgis-lifecycle-20261031','standalone')",'join(repo,'+json.dumps(standalone.relative_to(R).as_posix())+')');text=text.replace("join(repo,'apps/admin/.runtime/postgis-lifecycle-20261031/BUILD_ID')",'join(repo,'+json.dumps((root/'BUILD_ID').relative_to(R).as_posix())+')');(E/'contracts.mjs').write_text(text,encoding='utf-8',newline='\n')
print('Isolated Admin0.2.34 ready',flush=True)
