from pathlib import Path
import json,os,subprocess,sys,time
E=Path(__file__).resolve().parent;env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};g=[]
for name in ['capture-fixture','native-gates','reference-timeouts','reference-setup','reference-tls-setup','run-runtime','finish-runtime']:
 if name=='reference-setup':
  deadline=time.monotonic()+180
  while not all((E/(n+'-live.json')).exists() for n in ['reference','reference-tls']):
   assert time.monotonic()<deadline,'owned reference readiness deadline';time.sleep(.2)
 start=time.monotonic()
 with (E/(name+'-execution.log')).open('wb') as f:p=subprocess.run([sys.executable,'-B',str(E/(name+'.py'))],env=env,stdout=f,stderr=subprocess.STDOUT)
 g.append({'gate':name,'exit':p.returncode,'seconds':round(time.monotonic()-start,2)});(E/'execution-checkpoint.json').write_text(json.dumps(g,indent=2)+'\n');print(name,p.returncode,flush=True)
 if p.returncode:raise SystemExit(p.returncode)
