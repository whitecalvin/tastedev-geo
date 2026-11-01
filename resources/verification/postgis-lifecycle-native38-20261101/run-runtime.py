from pathlib import Path
import hashlib,json,os,subprocess,sys,time
R=Path.cwd();E=Path(__file__).resolve().parent;records=[];env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))}
for name in ['http-lifecycle','tls-probes','tls-http','reference-tls-http']:
 start=time.monotonic()
 with (E/(name+'-gate.log')).open('wb') as log:p=subprocess.run([sys.executable,'-B',str(E/(name+'.py'))],env=env,stdout=log,stderr=subprocess.STDOUT)
 records.append({'gate':name,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'scriptSha256':hashlib.sha256((E/(name+'.py')).read_bytes()).hexdigest(),'logSha256':hashlib.sha256((E/(name+'-gate.log')).read_bytes()).hexdigest()});(E/'runtime-gates-progress.json').write_text(json.dumps(records,indent=2)+'\n');print(name,p.returncode,flush=True)
 if p.returncode:raise SystemExit(p.returncode)
(E/'runtime-gates-final.json').write_text(json.dumps(records,indent=2)+'\n')
