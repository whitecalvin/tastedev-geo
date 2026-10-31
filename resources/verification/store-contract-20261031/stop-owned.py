from pathlib import Path
import json,os,subprocess,time
E=Path(__file__).resolve().parent;R=Path.cwd();d=json.loads((E/'private/environment.json').read_text());pg=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))}
def sql(db,text):return subprocess.check_output([str(pg/'psql.exe'),'-X','-At','-h','127.0.0.1','-p',str(d['port']),'-U','store_owner','-d',db,'-c',text],env=env,text=True).strip()
assert Path(sql('postgres',"SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve()
assert sql('tastegeo_discovery_20261031','SELECT marker FROM public.test_environment')==d['marker']
version=sql('tastegeo_discovery_20261031',"SELECT json_build_object('postgres',version(),'postgis',postgis_full_version(),'applicationRoleNonSuperuser',(SELECT NOT rolsuper AND NOT rolcreatedb AND NOT rolcreaterole FROM pg_roles WHERE rolname='store_app'),'rows',(SELECT json_agg(x) FROM (SELECT id,label,ST_AsText(geom) geom FROM discovery.included ORDER BY id)x))")
state=json.loads(version);assert state['applicationRoleNonSuperuser'] and [r['label'] for r in state['rows']]==['same','same'];(E/'environment-public.json').write_text(json.dumps(state,indent=2)+'\n')
(E/'reference/stop').touch()
for _ in range(90):
 if (E/'reference-live-shutdown.json').exists():break
 time.sleep(.5)
assert json.loads((E/'reference-live-shutdown.json').read_text())['ownedReferenceExited']
with (E/'pg-stop.log').open('wb') as f:subprocess.run([str(pg/'pg_ctl.exe'),'-D',d['data'],'-m','fast','-w','stop'],env=env,stdout=f,stderr=subprocess.STDOUT,check=True)
(E/'shutdown.json').write_text(json.dumps({'ownedPostgisStopped':True,'dataDirectoryAndMarkerVerifiedBeforeStop':True,'ownedReferenceExited':True,'ownedNativeExited':json.loads((E/'native-shutdown.json').read_text())['ownedNativeExited'],'fixturesAndOldEvidenceRetained':True,'operatingDataOrServicesTouched':False},indent=2)+'\n')
print('Owned Native, reference and PostGIS stopped; owned fixtures and original evidence retained.')
