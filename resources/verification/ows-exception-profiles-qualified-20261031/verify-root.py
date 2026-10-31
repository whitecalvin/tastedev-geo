from pathlib import Path
import json,os,time,subprocess,sys
R=Path.cwd();E=R/'resources/verification/ows-exception-profiles-20261031';deadline=time.monotonic()+1200
while not (E/'final-artifact.json').exists() or '/root-candidate/' not in json.loads((E/'final-artifact.json').read_text())['path']:
 assert time.monotonic()<deadline,'Artifact wait deadline';time.sleep(1)
a=json.loads((E/'final-artifact.json').read_text());exe=R/a['path'];env=dict(os.environ,PYTHONUTF8='1');gates=[]
def run(name,args,more=None):
 with (E/(name+'.log')).open('wb') as log:p=subprocess.run(args,env={**env,**(more or {})},stdout=log,stderr=subprocess.STDOUT)
 gates.append({'name':name,'exit':p.returncode});(E/'live-gates-progress.json').write_text(json.dumps(gates,indent=2)+'\n');print(name,p.returncode,flush=True);assert p.returncode==0,name
run('matrix-root',[sys.executable,'-B',str(E/'measure-root.py'),'root',str(exe)])
(E/'native-write-final/stop').touch()
log=(E/'native-root-supervisor.log').open('wb');child=subprocess.Popen([sys.executable,'-B',str(E/'native-live.py'),'native-root',str(exe),'samples'],env=env,stdout=log,stderr=subprocess.STDOUT)
try:
 for _ in range(240):
  if (E/'native-root-live.json').exists():break
  assert child.poll() is None,'Native startup failed';time.sleep(.5)
 else:raise RuntimeError('Native readiness deadline')
 base=json.loads((E/'native-root-live.json').read_text())['baseUrl'];auth=json.loads((E/'native-root/auth.json').read_text())
 run('native-root-workflow',[sys.executable,'-B',str(E/'routed-workflow-root.py'),base,'native-root-workflow',auth['admin'],auth['reader']])
 run('fid-root',[sys.executable,'-B',str(E/'verify-fids-root.py')])
 run('workspace-root',[sys.executable,'-B',str(E/'regress-workspace-root.py')])
finally:
 (E/'native-root/stop').touch();child.wait(30);log.close()
run('common-configured-root',[sys.executable,'-B',str(E/'regress-common-root.py')])
node=str(R/'resources/verification/node-security-20261029/node.exe');ne={'VISIBILITY_NATIVE_EXE':str(exe),'VISIBILITY_NATIVE_SHA256':a['sha256'],'TSX_TSCONFIG_PATH':str(R/'apps/admin/tsconfig.json')}
run('visibility-root',[node,str(E/'native-matrix.mjs'),'visibility-root'],ne)
run('admin-root',[node,'--import',str(R/'apps/admin/node_modules/tsx/dist/loader.mjs'),str(E/'prior-contract-revalidation.mjs'),'after','admin-root'],ne)
(E/'live-gates-final.json').write_text(json.dumps(gates,indent=2)+'\n');print('Live qualification sequence PASS',flush=True)
