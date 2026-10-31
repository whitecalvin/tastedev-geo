from pathlib import Path
import json,os,subprocess,uuid
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());P=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};base=[str(P/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner']
def sql(db,q):return subprocess.check_output(base+['-d',db,'-c',q],env=env,text=True).strip()
assert Path(sql('tastegeo_lifecycle_20261031',"SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve();assert sql('tastegeo_lifecycle_20261031','SELECT marker FROM public.test_environment')==d['marker']
sql('postgres',"CREATE DATABASE tastegeo_discovery_20261031 TEMPLATE template0 LOCALE_PROVIDER icu ICU_LOCALE 'und'");marker=uuid.uuid4().hex;sql('tastegeo_discovery_20261031',f"CREATE EXTENSION postgis; CREATE ROLE store_app LOGIN; GRANT CREATE ON DATABASE tastegeo_discovery_20261031 TO store_app; CREATE TABLE public.test_environment(marker text); INSERT INTO public.test_environment VALUES('{marker}'); GRANT SELECT ON public.test_environment TO store_app")
env.update(CARGO_TARGET_DIR=str(R/'target/release-gate'),CARGO_BUILD_JOBS='2',TASTEGEO_DISCOVERY_MARKER=marker,TASTEGEO_DISCOVERY_TEST_URL=f"host=127.0.0.1 port={d['port']} dbname=tastegeo_discovery_20261031 user=store_app sslmode=disable")
for mode in ['debug','release']:
    if mode=='release':
        assert sql('tastegeo_discovery_20261031','SELECT marker FROM public.test_environment')==marker
        sql('tastegeo_discovery_20261031','DROP SCHEMA discovery CASCADE')
    with (E/('discovery-'+mode+'.log')).open('wb') as f:subprocess.run(['cargo','test','-p','tastegeo-store-postgis',*(['--release'] if mode=='release' else []),'--test','isolated_discovery','--','--ignored','--test-threads=1'],env=env,stdout=f,stderr=subprocess.STDOUT,check=True)
    print('discovery',mode,'PASS',flush=True)
