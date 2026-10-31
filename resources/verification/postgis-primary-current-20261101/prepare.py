from pathlib import Path
import hashlib,json,os,socket,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;P=R/'resources/verification/postgis-lifecycle-20261031';Q=R/'resources/verification/reference3-current-20261031';B=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';private=E/'private';private.mkdir(exist_ok=False)
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
d=json.loads((P/'private/environment.json').read_text());assert Path(d['data']).resolve()==(P/'private/pgdata').resolve();assert json.loads((P/'owned-shutdown.json').read_text())['ownedPostgisStopped']
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))}
artifact=json.loads((P/'artifact.json').read_text());assert sha(R/artifact['path'])==artifact['sha256'];source=json.loads((P/'compiled-inputs.json').read_text());assert all(sha(R/n)==h for n,h in source.items());artifact['source']=source;(E/'artifact-reuse.json').write_text(json.dumps(artifact,indent=2)+'\n')
reuse=json.loads((Q/'preservation-reuse.json').read_text())
for n,h in {**reuse['adminInputs'],**reuse['adminOutputs'],**reuse['historicalCanonicalFiles']}.items():assert sha(R/n)==h,n
history={n:h for n,h in reuse['historicalCanonicalFiles'].items()}
for p in Q.iterdir():
    if p.is_file():history[p.relative_to(R).as_posix()]=sha(p)
reuse['historicalCanonicalFiles']=history;reuse['releaseNotesUnchangedSha256']=sha(R/'docs/releases/next.md');(E/'preservation-reuse.json').write_text(json.dumps(reuse,indent=2)+'\n')
reference=(Q/'reference-live.py').read_text().replace('resources/verification/reference3-current-20261031','resources/verification/postgis-primary-current-20261101').replace('ne.countries.r=ROLE_LOCKED\\nnurc.Img_Sample.r=ROLE_LOCKED\\nmode=HIDE','qa.included.r=ROLE_ADMINISTRATOR\\nmode=CHALLENGE');(E/'reference-live.py').write_text(reference)
audit=(Q/'audit-inputs.py').read_text();(E/'audit-inputs.py').write_text(audit)
for n in ['core-equivalence.json']:(E/n).write_bytes((Q/n).read_bytes())
with socket.socket() as s:s.bind(('127.0.0.1',d['port']))
with (E/'pg-start.log').open('wb') as f:subprocess.run([str(B/'pg_ctl.exe'),'-D',d['data'],'-l',str(private/'postgres.log'),'-w','start'],env=env,stdout=f,stderr=subprocess.STDOUT,check=True)
base=[str(B/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner']
def sql(db,q):return subprocess.check_output(base+['-d',db,'-c',q],env=env,text=True).strip()
assert Path(sql('tastegeo_lifecycle_20261031',"SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve();assert sql('tastegeo_lifecycle_20261031','SELECT marker FROM public.test_environment')==d['marker']
assert sql('tastegeo_discovery_20261031',"SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND usename='store_app'")=='0'
assert sql('tastegeo_discovery_20261031',"SELECT string_agg(id::text,',' ORDER BY id) FROM discovery.included")=='7,8'
snapshot=sql('tastegeo_discovery_20261031',"SELECT json_agg(t) FROM (SELECT id,label,ST_AsEWKB(geom)::text geom FROM discovery.included ORDER BY id)t")
d.update(discoveryUrl=f"host=127.0.0.1 port={d['port']} dbname=tastegeo_discovery_20261031 user=store_app sslmode=disable",before=snapshot)
(private/'environment.json').write_text(json.dumps(d,indent=2)+'\n');(E/'environment-check.json').write_text(json.dumps({'ownedClusterIdentityAndMarkerChecked':True,'minimumRole':'ordinary non-superuser store_app','existingFixtureIds':[7,8],'beforeSha256':hashlib.sha256(snapshot.encode()).hexdigest(),'existingDataChanged':False,'operatingConnectionsUsed':False},indent=2)+'\n');(E/'checkpoint.json').write_text(json.dumps({'status':'IN_PROGRESS','finding':'A-POSTGIS-PRIMARY-KEY-DISCOVERY','baseline':'3e7f5f0','nativeSha256':artifact['sha256'],'next':'Fresh GeoServer/Native WFS6 plus anonymous denial; reuse current unchanged component gates.'},indent=2)+'\n');print('Owned PostGIS resumed and immutable fixture identity verified; Native and prior gates reused by hashes.')
