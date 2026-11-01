from pathlib import Path
import hashlib,json,os,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))};env.update(CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='1');g=[];pkgs=['-p','tastegeo-server','-p','tastegeo-wfs','-p','tastegeo-ogc-common'];sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();a=json.loads((E/'artifact-reuse.json').read_text());before={n:sha(R/n) for n in a['source']};assert before==a['source']
g=json.loads((E/'native-gates-progress.json').read_text());assert g[0]['name']=='debug' and g[0]['exit']==0
for name,args in [('debug',['cargo','test',*pkgs]),('release',['cargo','test','--release',*pkgs]),('clippy',['cargo','clippy',*pkgs,'--all-targets','--all-features','--','-D','warnings']),('format',['cargo','fmt',*pkgs,'--','--check'])]:
 if any(x['name']==name and x['exit']==0 for x in g):continue
 start=time.time()
 with (E/('native-'+name+'.log')).open('wb') as f:p=subprocess.run(args,env=env,stdout=f,stderr=subprocess.STDOUT)
 g.append({'name':name,'exit':p.returncode,'seconds':round(time.time()-start,2),'command':args});(E/'native-gates-progress.json').write_text(json.dumps(g,indent=2)+'\n');print(name,p.returncode,flush=True)
 assert p.returncode==0,name
assert before=={n:sha(R/n) for n in a['source']};assert sha(R/a['path'])==a['sha256']
(E/'native-gates-final.json').write_text(json.dumps(g,indent=2)+'\n');print('Native component source stable and existing Release executable retained.',flush=True)
