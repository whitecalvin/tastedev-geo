"""Resume failed Admin type-check/build; retain the successful ordinary tests."""
from pathlib import Path
import hashlib,json,os,shutil,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;A=R/'artifacts/build/postgis-composite-admin-server-restore-final-20261105/app';A.mkdir(parents=True,exist_ok=True)
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
previous=json.loads((E/'admin-server-restore-build-progress.json').read_text())
assert [(g['name'],g['exit']) for g in previous]==[('test',0),('server-test',0),('lint',0),('build',1)]
for g in previous:assert sha(E/('admin-server-restore-'+g['name']+'.log'))==g['logSha256']
baseline=json.loads((E/'admin-server-restore-build.json').read_text())
for n,h in baseline['inputs'].items():
 current=R/n
 if n=='apps/admin/components/feature-operations.tsx':
  original=current.read_text(encoding='utf-8').replace('Error?t(error.message):','Error?error.message:')
  old=R/'artifacts/build/postgis-composite-admin-server-restore-20261105/app/components/feature-operations.tsx'
  assert original==old.read_text(encoding='utf-8') and sha(old)==h
 else:assert sha(current)==h,n
assert all(sha(E/('admin-server-restore-resume-'+g['name']+'.log'))==g['logSha256'] for g in baseline['gates'])
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','apps/admin'],text=True).splitlines();inputs={};changed=[]
allowed={'components/feature-operations.tsx','components/feature-editor.tsx','tests/feature-save-intent.test.ts'}
for name in names:
 p=R/name
 if not p.is_file() or p.name.startswith('.env'):continue
 rel=p.relative_to(R/'apps/admin');dest=A/rel
 if dest.is_file() and sha(dest)!=sha(p) and rel.as_posix() not in ('next-env.d.ts','tsconfig.json'):
  assert rel.as_posix() in allowed or rel.as_posix().startswith('lib/i18n/messages/'),rel
  changed.append(rel.as_posix())
 dest.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(p,dest);inputs[name]=sha(p)
proof={'ordinaryTestsReused':393,'serverTestsReused':4,'priorGates':previous[:2],'changedSinceSuccessfulTests':changed,'scope':'Changed test source rerun; new translation dictionaries tested; component role/null and late-draft guard checked by lint/build and actual browser. Other production lib, route, test and dependency inputs unchanged.'}
(E/'admin-server-restore-final-test-reuse.json').write_text(json.dumps(proof,indent=2)+'\n')
node=R/'resources/verification/node-security-20261029/node.exe';dist='.runtime/postgis-composite-server-restore-final-20261105';tmp=E/'private-tmp/admin-server-restore-build'
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG','NEXT_'))};env.update(PATH=str(node.parent)+os.pathsep+env['PATH'],TASTEGEO_DIST_DIR=dist,__NEXT_PROCESSED_ENV='true',NEXT_TELEMETRY_DISABLED='1',TEMP=str(tmp),TMP=str(tmp),TMPDIR=str(tmp))
commands=[('lint',[str(node),str(A/'node_modules/eslint/bin/eslint.js'),'components/feature-operations.tsx','--max-warnings','0']),('build',[str(node),str(A/'node_modules/next/dist/bin/next'),'build','--webpack'])]
if not (A/'node_modules').exists():
 subprocess.run(['C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe','-NoProfile','-Command',f"New-Item -ItemType Junction -Path '{A/'node_modules'}' -Target '{R/'apps/admin/node_modules'}' | Out-Null"],check=True,creationflags=subprocess.CREATE_NO_WINDOW)
records=[]
for name,args in commands:
 log=E/('admin-server-restore-final-'+name+'.log');assert not log.exists(),'Preserve prior attempt before a retry'
 start=time.monotonic()
 with log.open('wb') as stream:result=subprocess.run(args,cwd=A,env=env,stdout=stream,stderr=subprocess.STDOUT)
 records.append({'name':name,'exit':result.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':sha(log)})
 (E/'admin-server-restore-final-progress.json').write_text(json.dumps(records,indent=2)+'\n');print('Admin resume '+name+' '+str(result.returncode),flush=True)
 assert result.returncode==0,name
root=A/dist;standalone=root/'standalone';shutil.copy2(standalone/'server.js',standalone/'server.cjs');shutil.copytree(root/'static',standalone/dist/'static',dirs_exist_ok=True);shutil.copytree(A/'public',standalone/'public',dirs_exist_ok=True)
assert all(sha(R/name)==digest for name,digest in inputs.items())
outputs={p.relative_to(R).as_posix():sha(p) for p in root.rglob('*') if p.is_file()}
(E/'admin-server-restore-final-build.json').write_text(json.dumps({'version':json.loads((A/'package.json').read_text())['version'],'buildId':(root/'BUILD_ID').read_text().strip(),'standalone':standalone.relative_to(R).as_posix(),'inputs':inputs,'outputs':outputs,'gates':records,'priorTestReuse':proof,'installerPackage':False},indent=2)+'\n')
print('Current server-backed restore Admin captured; unrelated Native gates reused',flush=True)
