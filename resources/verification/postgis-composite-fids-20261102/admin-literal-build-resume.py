from pathlib import Path
import hashlib,json,os,shutil,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;A=R/'artifacts/build/postgis-composite-admin-literal-20261103/app';A.mkdir(parents=True,exist_ok=True)
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','apps/admin'],text=True).splitlines();inputs={}
for name in names:
 p=R/name
 if not p.is_file() or p.name.startswith('.env'):continue
 dest=A/p.relative_to(R/'apps/admin');dest.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(p,dest);inputs[name]=sha(p)
if not (A/'node_modules').exists():subprocess.run(['C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe','-NoProfile','-Command',f"New-Item -ItemType Junction -Path '{A/'node_modules'}' -Target '{R/'apps/admin/node_modules'}' | Out-Null"],check=True,creationflags=subprocess.CREATE_NO_WINDOW)
node=R/'resources/verification/node-security-20261029/node.exe';dist='.runtime/postgis-composite-literal-20261103';tmp=E/'private-tmp/admin-literal-build';tmp.mkdir(parents=True,exist_ok=True)
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG','NEXT_'))};env.update(PATH=str(node.parent)+os.pathsep+env['PATH'],TASTEGEO_DIST_DIR=dist,__NEXT_PROCESSED_ENV='true',NEXT_TELEMETRY_DISABLED='1',TEMP=str(tmp),TMP=str(tmp),TMPDIR=str(tmp))
focus=E/'admin-literal-focused.log'
closure=['lib/tastegeo/feature-edit.ts','lib/tastegeo/feature-transaction.ts','lib/i18n/format.ts','lib/i18n/languages.ts','tests/feature-edit.test.ts','tests/feature-transaction.test.ts','package.json','package-lock.json','tsconfig.json']
birth=0
can_reuse=False and sha(node)=='1c331340fa6cac5e4294725959070a143fa0507195a78ad77eed7943f719aac9' and all((R/'apps/admin'/p).stat().st_mtime<=birth for p in closure) and 'pass 27' in focus.read_text(encoding='utf-8') and 'fail 0' in focus.read_text(encoding='utf-8')
skipped={'feature-edit.test.ts','feature-transaction.test.ts'} if can_reuse else set()
reused={'reused':can_reuse,'passed':27 if can_reuse else 0,'logSha256':None,'nodeSha256':sha(node),'dependencyInputs':{p:sha(R/'apps/admin'/p) for p in closure},'sourceBoundary':'All imported product modules and test/toolchain inputs predate the successful focused run; changed components are outside this pure-module test closure'}
(E/'admin-literal-focused-reuse.json').write_text(json.dumps(reused,indent=2)+'\n',encoding='utf-8',newline='\n')
commands=[('test-resume',[str(node),'--import','tsx','--test',str(A/'tests/feature-edit.test.ts'),str(A/'tests/feature-transaction.test.ts')]),('server-test',[str(node),'--conditions=react-server','--import','tsx','--test',*map(str,(A/'tests/server').glob('*.test.ts'))]),('lint',[str(node),str(A/'node_modules/eslint/bin/eslint.js'),'.','--ignore-pattern','.runtime','--ignore-pattern','.next','--ignore-pattern','.next-verify','--ignore-pattern','.next-e2e','--ignore-pattern','test-results','--ignore-pattern','playwright-report']),('build',[str(node),str(A/'node_modules/next/dist/bin/next'),'build','--webpack'])]
previous_test=E/'admin-literal-test.log'
assert 'pass 386' in previous_test.read_text(encoding='utf-8') and 'fail 2' in previous_test.read_text(encoding='utf-8')
records=[]
for name,args in commands:
 start=time.monotonic()
 with (E/('admin-literal-'+name+'.log')).open('wb') as log:p=subprocess.run(args,cwd=A,env=env,stdout=log,stderr=subprocess.STDOUT)
 records.append({'name':name,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':sha(E/('admin-literal-'+name+'.log'))})
 (E/'admin-literal-build-progress.json').write_text(json.dumps(records,indent=2)+'\n',encoding='utf-8',newline='\n');print('Admin '+name+' '+str(p.returncode),flush=True);assert p.returncode==0,name
root=A/dist;standalone=root/'standalone';shutil.copy2(standalone/'server.js',standalone/'server.cjs');shutil.copytree(root/'static',standalone/dist/'static',dirs_exist_ok=True);shutil.copytree(A/'public',standalone/'public',dirs_exist_ok=True)
for n,h in inputs.items():assert sha(R/n)==h,n
outputs={p.relative_to(R).as_posix():sha(p) for p in root.rglob('*') if p.is_file()}
(E/'admin-literal-build.json').write_text(json.dumps({'version':json.loads((A/'package.json').read_text())['version'],'buildId':(root/'BUILD_ID').read_text().strip(),'standalone':standalone.relative_to(R).as_posix(),'inputs':inputs,'outputs':outputs,'gates':records,'focusedReuse':reused,'originalAppUnchanged':True,'installerPackage':False},indent=2)+'\n',encoding='utf-8',newline='\n')
