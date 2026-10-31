from pathlib import Path
import hashlib,json,os,shutil,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());pg=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe';g=[]
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))};env.update(CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='2',POSTGIS_URL=d['editUrl'],TASTEGEO_DISCOVERY_TEST_URL=d['discoveryUrl'],TASTEGEO_DISCOVERY_MARKER=d['marker'],TASTEGEO_TEST_DATA_DIR=d['data'])
def sql(db,text):return subprocess.check_output([str(pg),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','store_owner','-d',db,'-c',text],env=env,text=True).strip()
assert Path(sql('postgres',"SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve()
assert sql('tastegeo_discovery_20261031','SELECT marker FROM public.test_environment')==d['marker']
sql('tastegeo_edit_20261013',"CREATE TABLE public.seed(id bigint PRIMARY KEY, name text NOT NULL, geom geometry(Point,4326)); INSERT INTO public.seed VALUES(1,'seed',ST_Point(127,37,4326))")
def run(name,args):
 start=time.time()
 with (E/(name+'.log')).open('wb') as f:p=subprocess.run(args,env=env,stdout=f,stderr=subprocess.STDOUT)
 g.append({'name':name,'exit':p.returncode,'seconds':round(time.time()-start,2),'command':args});(E/'gates-progress.json').write_text(json.dumps(g,indent=2)+'\n');print(name,p.returncode,flush=True);assert p.returncode==0,name
for profile,suffix in [([], 'debug'),(['--release'],'release')]:
 sql('tastegeo_discovery_20261031','DROP SCHEMA discovery CASCADE');env['TASTEGEO_TEST_RUN']='store'+suffix
 run(suffix,['cargo','test',*profile,'-p','tastegeo-store-postgis','--','--include-ignored','--test-threads=1','--nocapture'])
run('clippy',['cargo','clippy','-p','tastegeo-store-postgis','--all-targets','--all-features','--','-D','warnings'])
run('format',['cargo','fmt','-p','tastegeo-store-postgis','--','--check'])
sources=[p for p in (R/'crates').rglob('*') if p.is_file() and p.suffix in {'.rs','.toml'}]+[R/n for n in ['Cargo.toml','Cargo.lock','rust-toolchain.toml']]
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();before={p.relative_to(R).as_posix():sha(p) for p in sources}
run('release-build',['cargo','build','--release','-p','tastegeo-server','--bin','tastegeo-server'])
assert before=={p.relative_to(R).as_posix():sha(p) for p in sources},'source changed during build'
dest=R/'artifacts/build/store-contract-20261031';dest.mkdir(exist_ok=False)
for ext in ['exe','pdb']:
 p=R/('target/release-gate/release/tastegeo-server.'+ext)
 if p.exists():shutil.copy2(p,dest/p.name)
(E/'artifact.json').write_text(json.dumps({'path':(dest/'tastegeo-server.exe').relative_to(R).as_posix(),'sha256':sha(dest/'tastegeo-server.exe'),'source':before,'sourceStableThroughoutBuild':True,'package':False},indent=2)+'\n')
(E/'gates-final.json').write_text(json.dumps(g,indent=2)+'\n')
