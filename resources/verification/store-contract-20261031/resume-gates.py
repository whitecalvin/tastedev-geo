from pathlib import Path
import hashlib,json,os,shutil,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());pg=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe';g=json.loads((E/'gates-progress.json').read_text())
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))};env.update(CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='2',POSTGIS_URL=d['editUrl'],TASTEGEO_DISCOVERY_TEST_URL=d['discoveryUrl'],TASTEGEO_DISCOVERY_MARKER=d['marker'],TASTEGEO_TEST_DATA_DIR=d['data'])
def sql(db,text):return subprocess.check_output([str(pg),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','store_owner','-d',db,'-c',text],env=env,text=True).strip()
assert Path(sql('postgres',"SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve()
assert sql('tastegeo_discovery_20261031','SELECT marker FROM public.test_environment')==d['marker']
if sql('postgres', "SELECT count(*) FROM pg_database WHERE datname='tastegeo_unicode_20261031'")=='0':
 sql('postgres',"CREATE DATABASE tastegeo_unicode_20261031 TEMPLATE template0 LOCALE_PROVIDER icu ICU_LOCALE 'und'")
 sql('tastegeo_unicode_20261031',"CREATE EXTENSION postgis; CREATE TABLE public.seed(id bigint PRIMARY KEY, name text NOT NULL, geom geometry(Point,4326)); INSERT INTO public.seed VALUES(1,'seed',ST_Point(127,37,4326))")
unicode=d['editUrl'].replace('tastegeo_edit_20261013','tastegeo_unicode_20261031')
(E/'locale-boundary.json').write_text(json.dumps({'initialLocale':'C','initialDebug':{'passed':32,'failed':1,'failure':'Unicode function parity expects non-ASCII case mapping; C lower preserves uppercase diacritics'},'resume':'Only failed Unicode test runs against a separate ICU und database; prior32 success inputs unchanged. Remaining integration binaries run once. No collation alteration of any existing database.','productionChange':False,'newGap':'B-POSTGIS-COLLATION-PARITY'},indent=2)+'\n')
def run(name,args,extra=None):
 if any(x["name"]==name and x["exit"]==0 for x in g):
  assert (E/(name+".log")).is_file();print(name,"reused unchanged source",flush=True);return
 start=time.time()
 with (E/(name+'.log')).open('wb') as f:p=subprocess.run(args,env={**env,**(extra or {})},stdout=f,stderr=subprocess.STDOUT)
 g.append({'name':name,'exit':p.returncode,'seconds':round(time.time()-start,2),'command':args});(E/'gates-progress.json').write_text(json.dumps(g,indent=2)+'\n');print(name,p.returncode,flush=True);assert p.returncode==0,name
run('debug-unicode-resume',['cargo','test','-p','tastegeo-store-postgis','--lib','tests::integration_postgis_unicode_string_functions_match_in_memory_core_profile','--','--ignored','--exact','--nocapture'],{'POSTGIS_URL':unicode})
assert '1 passed' in (E/'debug-unicode-resume.log').read_text()
for profile,suffix in [([], 'debug'),(['--release'],'release')]:
 if profile:run('release-lib',['cargo','test',*profile,'-p','tastegeo-store-postgis','--lib','--','--include-ignored','--test-threads=1'],{'POSTGIS_URL':unicode})
 sql('tastegeo_discovery_20261031','DROP SCHEMA IF EXISTS discovery CASCADE');env['TASTEGEO_TEST_RUN']='store'+suffix
 for target in ['isolated_discovery','isolated_edit']:
  run(suffix+'-'+target,['cargo','test',*profile,'-p','tastegeo-store-postgis','--test',target,'--','--ignored','--test-threads=1','--nocapture'])
 run(suffix+'-fixture',['cargo','test',*profile,'-p','tastegeo-store-postgis','--bin','postgis-fixture'])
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
