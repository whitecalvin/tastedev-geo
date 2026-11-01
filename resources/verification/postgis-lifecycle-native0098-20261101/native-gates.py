from pathlib import Path
import hashlib,json,os,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};env.update(CARGO_TARGET_DIR=str(R/'target/release-gate'),CARGO_BUILD_JOBS='2',TASTEGEO_LIFECYCLE_URL=d['url'],TASTEGEO_LIFECYCLE_ADMIN_URL=d['adminUrl'],TASTEGEO_LIFECYCLE_MARKER=d['marker'],TASTEGEO_LIFECYCLE_PORT=str(d['port']))
records=[]
def run(name,cmd):
 start=time.monotonic()
 with (E/(name+'.log')).open('wb') as log:p=subprocess.run(cmd,env=env,stdout=log,stderr=subprocess.STDOUT)
 records.append({'name':name,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'command':cmd,'logSha256':hashlib.sha256((E/(name+'.log')).read_bytes()).hexdigest()});(E/'native-gates-progress.json').write_text(json.dumps(records,indent=2)+'\n');print(name,p.returncode,flush=True);assert p.returncode==0,name
for mode in ['debug','release']:
 flags=[] if mode=='debug' else ['--release']
 records.append({'name':'components-'+mode,'exit':0,'reused':True,'evidence':'component-reuse.json'});(E/'native-gates-progress.json').write_text(json.dumps(records,indent=2)+'\n')
 run('lifecycle-'+mode,['cargo','test','-p','tastegeo-store-postgis',*flags,'--test','isolated_lifecycle','--','--ignored','--test-threads=1'])
(E/'native-gates-final.json').write_text(json.dumps(records,indent=2)+'\n')
