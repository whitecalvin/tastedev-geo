from pathlib import Path
import subprocess,json,os
R=Path.cwd();E=Path(__file__).resolve().parent;APP=R/'apps/admin';NODE=R/'resources/verification/node-security-20261029/node.exe';env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))};gates=[]
for label,args in [
 ('admin-unit-resume',['--import','tsx','--test','--test-name-pattern','explicit anonymous, valid Basic and Bearer requests preserve their intended authentication','tests/connection-credentials.test.ts']),
 ('admin-server-unit-final',['--conditions=react-server','--import','tsx','--test',*[str(p.relative_to(APP)) for p in (APP/'tests/server').glob('*.test.ts')]]),
 ('admin-lint-final',['node_modules/eslint/bin/eslint.js','.',*sum([['--ignore-pattern',p] for p in ['.runtime','.next','.next-verify','.next-e2e','test-results','playwright-report']],[])])]:
 with (E/(label+'.log')).open('wb') as log:p=subprocess.run([str(NODE),*args],cwd=APP,env=env,stdout=log,stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
 gates.append({'name':label,'exit':p.returncode});(E/'admin-checks-resume.json').write_text(json.dumps({'gates':gates,'reason':'Current0.2.31 package/lock metadata and native recoverable result boundary changed; build already valid and not repeated'},indent=2)+'\n');assert p.returncode==0,label+' failed; inspect owned log';print(label,'PASS',flush=True)
