from pathlib import Path
import hashlib,json,os,socket,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;P=R/'resources/verification/postgis-lifecycle-20261031';Q=R/'resources/verification/reference3-cog-current-20261101';B=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';private=E/'private';private.mkdir(exist_ok=False)
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
d=json.loads((P/'private/environment.json').read_text());assert Path(d['data']).resolve()==(P/'private/pgdata').resolve();assert json.loads((P/'owned-shutdown.json').read_text())['ownedPostgisStopped']
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))}
artifact=json.loads((Q/'artifact-reuse.json').read_text());assert sha(R/artifact['path'])==artifact['sha256'];assert all(sha(R/n)==h for n,h in artifact['source'].items());(E/'artifact-reuse.json').write_text(json.dumps(artifact,indent=2)+'\n')
H=R/'resources/verification/geotiff-anchor-native0098-20261101';reuse=json.loads((H/'preservation-reuse.json').read_text())
for n,h in {**reuse['adminInputs'],**reuse['adminOutputs'],**reuse['historicalCanonicalFiles']}.items():assert sha(R/n)==h,n
history={n:h for n,h in reuse['historicalCanonicalFiles'].items()}
for p in H.iterdir():
    if p.is_file():history[p.relative_to(R).as_posix()]=sha(p)
reuse['historicalCanonicalFiles']=history;reuse['releaseNotesUnchangedSha256']=sha(R/'docs/releases/next.md');(E/'preservation-reuse.json').write_text(json.dumps(reuse,indent=2)+'\n')
(E/'core-equivalence.json').write_bytes((Q/'core-equivalence.json').read_bytes())
with socket.socket() as s:s.bind(('127.0.0.1',d['port']))
with (E/'pg-start.log').open('wb') as f:subprocess.run([str(B/'pg_ctl.exe'),'-D',d['data'],'-l',str(private/'postgres.log'),'-w','start'],env=env,stdout=f,stderr=subprocess.STDOUT,check=True)
base=[str(B/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner']
def sql(db,q):return subprocess.check_output(base+['-d',db,'-c',q],env=env,text=True).strip()
assert Path(sql('tastegeo_lifecycle_20261031',"SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve();assert sql('tastegeo_lifecycle_20261031','SELECT marker FROM public.test_environment')==d['marker']

name='tastegeo_global_0098_20261101';role='wfs_global_0098_app';sql('postgres',"CREATE DATABASE "+name+" TEMPLATE template0 LOCALE_PROVIDER icu ICU_LOCALE 'und'")
marker=__import__('uuid').uuid4().hex
sql(name,"CREATE EXTENSION postgis; CREATE ROLE "+role+" LOGIN; CREATE TABLE public.test_environment(marker text); INSERT INTO public.test_environment VALUES('"+marker+"'); GRANT SELECT ON public.test_environment TO "+role)
for schema in ['native','reference']:
 sql(name,"CREATE SCHEMA "+schema+" AUTHORIZATION "+role+"; CREATE TABLE "+schema+".points(id serial PRIMARY KEY,name text NOT NULL CHECK(name <> 'reject_marker_policy'),geom geometry(Point,4326)); ALTER TABLE "+schema+".points OWNER TO "+role+"; GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA "+schema+" TO "+role+"; INSERT INTO "+schema+".points VALUES(1,'seed',ST_Point(127,37,4326)); SELECT setval('"+schema+".points_id_seq',10)")
d.update(database=name,applicationRole=role,workflowMarker=marker)
(private/'environment.json').write_text(json.dumps(d,indent=2)+'\n');(E/'database.json').write_text(json.dumps({'port':d['port'],'database':name,'applicationRole':role,'host':'127.0.0.1'},indent=2)+'\n');(E/'checkpoint.json').write_text(json.dumps({'status':'IN_PROGRESS','finding':'A-WFS-GLOBAL-SERVICE-LEVELS','baseline':'77ef642','nativeSha256':artifact['sha256'],'next':'Prepare reference and Native; remove DB DDL privilege after lock table initialization; run both workflow96, rollback and restart/concurrency.'},indent=2)+'\n');print('Fresh owned writable DB/schema fixtures prepared; existing DBs retained.')
