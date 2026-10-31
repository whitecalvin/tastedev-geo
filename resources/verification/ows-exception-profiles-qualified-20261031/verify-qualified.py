from pathlib import Path
import json,os,time,subprocess,sys
R=Path.cwd();E=R/'resources/verification/ows-exception-profiles-20261031';deadline=time.monotonic()+1200
while not (E/'final-artifact.json').exists():
 assert time.monotonic()<deadline,'Artifact wait deadline';time.sleep(1)
a=json.loads((E/'final-artifact.json').read_text());exe=R/a['path'];env=dict(os.environ,PYTHONUTF8='1');gates=[]
def run(name,args,more=None):
 with (E/(name+'.log')).open('wb') as log:p=subprocess.run(args,env={**env,**(more or {})},stdout=log,stderr=subprocess.STDOUT)
 gates.append({'name':name,'exit':p.returncode});(E/'live-gates-progress.json').write_text(json.dumps(gates,indent=2)+'\n');print(name,p.returncode,flush=True);assert p.returncode==0,name
run('matrix-qualified',[sys.executable,'-B',str(E/'measure-qualified.py'),'qualified',str(exe)])
(E/'native-write-final/stop').touch()
log=(E/'native-qualified-supervisor.log').open('wb');child=subprocess.Popen([sys.executable,'-B',str(E/'native-live.py'),'native-qualified',str(exe),'samples'],env=env,stdout=log,stderr=subprocess.STDOUT)
try:
 for _ in range(240):
  if (E/'native-qualified-live.json').exists():break
  assert child.poll() is None,'Native startup failed';time.sleep(.5)
 else:raise RuntimeError('Native readiness deadline')
 base=json.loads((E/'native-qualified-live.json').read_text())['baseUrl'];auth=json.loads((E/'native-qualified/auth.json').read_text())
 run('native-qualified-workflow',[sys.executable,'-B',str(E/'routed-workflow-qualified.py'),base,'native-qualified-workflow',auth['admin'],auth['reader']])
 run('fid-qualified',[sys.executable,'-B',str(E/'verify-fids-qualified.py')])
 run('workspace-qualified',[sys.executable,'-B',str(E/'regress-workspace-qualified.py')])
finally:
 (E/'native-qualified/stop').touch();child.wait(30);log.close()
run('common-configured-qualified',[sys.executable,'-B',str(E/'regress-common-qualified.py')])
node=str(R/'resources/verification/node-security-20261029/node.exe');ne={'VISIBILITY_NATIVE_EXE':str(exe),'VISIBILITY_NATIVE_SHA256':a['sha256'],'TSX_TSCONFIG_PATH':str(R/'apps/admin/tsconfig.json')}
run('visibility-qualified',[node,str(E/'native-matrix.mjs'),'visibility-qualified'],ne)
run('admin-qualified',[node,'--import',str(R/'apps/admin/node_modules/tsx/dist/loader.mjs'),str(E/'prior-contract-revalidation.mjs'),'after','admin-qualified'],ne)
(E/'live-gates-final.json').write_text(json.dumps(gates,indent=2)+'\n');print('Live qualification sequence PASS',flush=True)
