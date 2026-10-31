from pathlib import Path
import json,os,subprocess,sys
R=Path.cwd();E=R/'resources/verification/ows-exception-profiles-20261031';a=json.loads((E/'final-artifact.json').read_text());exe=R/a['path'];env=dict(os.environ,PYTHONUTF8='1');gates=json.loads((E/'root-first-live-gates-progress.json').read_text())[:3]
assert all(g['exit']==0 for g in gates)
def run(name,args,more=None):
 with (E/(name+'.log')).open('wb') as log:p=subprocess.run(args,env={**env,**(more or {})},stdout=log,stderr=subprocess.STDOUT)
 gates.append({'name':name,'exit':p.returncode});(E/'live-gates-progress.json').write_text(json.dumps(gates,indent=2)+'\n');print(name,p.returncode,flush=True);assert p.returncode==0,name
run('workspace-root-r2',[sys.executable,'-B',str(E/'regress-workspace-root.py')])
run('common-configured-root',[sys.executable,'-B',str(E/'regress-common-root.py')])
node=str(R/'resources/verification/node-security-20261029/node.exe');ne={'VISIBILITY_NATIVE_EXE':str(exe),'VISIBILITY_NATIVE_SHA256':a['sha256'],'TSX_TSCONFIG_PATH':str(R/'apps/admin/tsconfig.json')}
run('visibility-root',[node,str(E/'native-matrix.mjs'),'visibility-root'],ne)
run('admin-root',[node,'--import',str(R/'apps/admin/node_modules/tsx/dist/loader.mjs'),str(E/'prior-contract-revalidation.mjs'),'after','admin-root'],ne)
(E/'live-gates-final.json').write_text(json.dumps(gates,indent=2)+'\n');print('Live qualification sequence PASS',flush=True)
