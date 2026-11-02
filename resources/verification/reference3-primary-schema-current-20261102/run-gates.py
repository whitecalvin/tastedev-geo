from pathlib import Path
from concurrent.futures import ThreadPoolExecutor,as_completed
import json,os,subprocess,sys,time
R=Path.cwd();E=Path(__file__).resolve().parent;a=json.loads((E/'artifact-reuse.json').read_text());exe=str(R/a['path']);node=str(R/'resources/verification/node-security-20261029/node.exe');env=dict(os.environ,PYTHONUTF8='1',VISIBILITY_NATIVE_EXE=exe,VISIBILITY_NATIVE_SHA256=a['sha256'],TSX_TSCONFIG_PATH=str(R/'apps/admin/tsconfig.json'));g=[]
deadline=time.monotonic()+180
while not (E/'reference-live.json').exists():
 assert time.monotonic()<deadline,'reference readiness deadline';time.sleep(.5)
jobs=[('matrix',[sys.executable,'-B',str(E/'measure-root.py'),'current',exe]),('common',[sys.executable,'-B',str(E/'regression-capture-final.py'),'common-current',exe]),('configured',[sys.executable,'-B',str(E/'regression-native-configured-r4.py'),'configured-current',exe]),('visibility',[node,str(E/'native-matrix.mjs'),'visibility-current']),('admin',[node,'--import',(R/'apps/admin/node_modules/tsx/dist/loader.mjs').as_uri(),str(E/'contracts.mjs'),'after','admin-current']),('workspace',[sys.executable,'-B',str(E/'workspace-run.py')])]
def run(job):
 name,args=job;start=time.time();private_tmp=E/'private-tmp'/name;private_tmp.mkdir(parents=True,exist_ok=True);job_env=dict(env,TEMP=str(private_tmp),TMP=str(private_tmp),TMPDIR=str(private_tmp))
 if name=='admin':
  deadline=time.monotonic()+1200
  while not (E/'admin-build.json').exists():
   assert time.monotonic()<deadline,'current Admin build readiness deadline';time.sleep(1)
 with (E/(name+'.log')).open('wb') as f:p=subprocess.run(args,env=job_env,stdout=f,stderr=subprocess.STDOUT)
 return {'name':name,'command':args,'exit':p.returncode,'seconds':round(time.time()-start,2)}
with ThreadPoolExecutor(max_workers=2) as pool:
 for future in as_completed([pool.submit(run,j) for j in jobs]):
  d=future.result();g.append(d);(E/'gates-progress.json').write_text(json.dumps(g,indent=2)+'\n');print(d['name'],d['exit'],flush=True)
(E/'gates-final.json').write_text(json.dumps(g,indent=2)+'\n');assert all(x['exit']==0 for x in g),'failed gate; preserve successes and resume only failed scope'
old=json.loads((R/'resources/verification/ows-exception-profiles-qualified-20261031/root-results.json').read_text());new=json.loads((E/'current-results.json').read_text());assert len(old['cases'])==len(new['cases'])==627
delta=[{'index':i,'case':x['case'],'old':x,'current':y} for i,(x,y) in enumerate(zip(old['cases'],new['cases'],strict=True)) if x['request']!=y['request'] or x['native']!=y['native'] or x['reference']!=y['reference']]
(E/'candidate-delta.json').write_text(json.dumps({'count':len(delta),'cases':delta,'oldNative':old['nativeSha256'],'newNative':a['sha256'],'scope':'Exact same selected contract request and normalized decision comparison; known existing30 differences are not cleared.'},indent=2)+'\n');print('candidate decision deltas',len(delta),flush=True)
