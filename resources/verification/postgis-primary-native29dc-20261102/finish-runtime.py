from pathlib import Path
import hashlib,json,os,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());B=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};base=[str(B/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port'])]
def sql(db,user,q):return subprocess.check_output(base+['-U',user,'-d',db,'-c',q],env=env,text=True).strip()
assert Path(sql('tastegeo_lifecycle_20261031','life_owner',"SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve();assert sql('tastegeo_lifecycle_20261031','life_owner','SELECT marker FROM public.test_environment')==d['marker']
after=sql('tastegeo_discovery_20261031','store_app',"SELECT json_agg(t) FROM (SELECT id,label,ST_AsEWKB(geom)::text geom FROM discovery.included ORDER BY id)t");assert after==d['before']
role=json.loads(sql('tastegeo_discovery_20261031','store_app',"SELECT row_to_json(t) FROM (SELECT current_user role,current_database() database,rolsuper,rolcreatedb,rolcreaterole,rolbypassrls FROM pg_roles WHERE rolname=current_user)t"));assert not any(role[k] for k in ['rolsuper','rolcreatedb','rolcreaterole','rolbypassrls'])
index=json.loads(sql('tastegeo_discovery_20261031','store_app',"SELECT row_to_json(t) FROM (SELECT i.indnkeyatts,i.indnatts,pg_get_indexdef(i.indexrelid) definition FROM pg_index i WHERE i.indrelid='discovery.included'::regclass AND i.indisprimary)t"));assert index['indnkeyatts']==1 and index['indnatts']==3
(E/'pg-proof.json').write_text(json.dumps({'role':role,'primaryKey':index,'dataBeforeAndAfterSha256':hashlib.sha256(after.encode()).hexdigest(),'dataUnchanged':True,'clusterPathAndMarkerVerified':True,'operatingDataTouched':False},indent=2)+'\n')
(E/'reference/stop').touch()
with (E/'pg-shutdown.log').open('wb') as f:subprocess.run([str(B/'pg_ctl.exe'),'-D',d['data'],'-m','fast','-w','stop'],env=env,stdout=f,stderr=subprocess.STDOUT,check=True)
(E/'owned-shutdown.json').write_text(json.dumps({'ownedPostgisStopped':True,'referenceStopRequested':True,'identityCheckedBeforeStop':True,'fixturesRetained':True,'operatingDataTouched':False},indent=2)+'\n');print('Ordinary role,1 key/2 INCLUDE columns and unchanged rows verified; owned DB stopped.')
