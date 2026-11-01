from pathlib import Path
import hashlib,json,os,subprocess,sys,time
R=Path.cwd();E=Path(__file__).resolve().parent;records=json.loads((E/'runtime-gates-attempt1.json').read_text())[:1];assert records[0]['exit']==0;assert hashlib.sha256((E/'http-lifecycle.py').read_bytes()).hexdigest()==records[0]['scriptSha256'];assert hashlib.sha256((E/'http-lifecycle-gate.log').read_bytes()).hexdigest()==records[0]['logSha256'];env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))}
for name in ['tls-probes','tls-http','reference-tls-http']:
 start=time.monotonic()
 with (E/(name+'-gate.log')).open('wb') as log:p=subprocess.run([sys.executable,'-B',str(E/(name+'.py'))],env=env,stdout=log,stderr=subprocess.STDOUT)
 records.append({'gate':name,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'scriptSha256':hashlib.sha256((E/(name+'.py')).read_bytes()).hexdigest(),'logSha256':hashlib.sha256((E/(name+'-gate.log')).read_bytes()).hexdigest()});(E/'runtime-gates-progress.json').write_text(json.dumps(records,indent=2)+'\n');print(name,p.returncode,flush=True)
 if p.returncode:raise SystemExit(p.returncode)
(E/'runtime-gates-final.json').write_text(json.dumps(records,indent=2)+'\n')
