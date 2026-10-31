from pathlib import Path
import hashlib,json,os,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());B=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};base=[str(B/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner']
def sql(db,q):return subprocess.check_output(base+['-d',db,'-c',q],env=env,text=True).strip()
assert sql(d['database'],'SELECT marker FROM public.test_environment')==d['workflowMarker']
assert Path(sql('tastegeo_lifecycle_20261031',"SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve();assert sql('tastegeo_lifecycle_20261031','SELECT marker FROM public.test_environment')==d['marker']
old=sql('tastegeo_discovery_20261031',"SELECT json_agg(t) FROM (SELECT id,label,ST_AsEWKB(geom)::text geom FROM discovery.included ORDER BY id)t");assert hashlib.sha256(old.encode()).hexdigest()==json.loads((R/'resources/verification/postgis-primary-current-20261101/pg-proof.json').read_text())['dataBeforeAndAfterSha256']
assert sql(d['database'],'SELECT count(*) FROM native.policy_features')=='0';assert sql(d['database'],'SELECT count(*) FROM native.policy_mutations')=='0'
role=sql(d['database'],"SELECT rolsuper,rolcreatedb,rolcreaterole,has_schema_privilege('wfs_routed_app','native','CREATE'),has_schema_privilege('wfs_routed_app','reference','CREATE'),has_table_privilege('wfs_routed_app','native.points','UPDATE'),has_sequence_privilege('wfs_routed_app','native.points_id_seq','USAGE') FROM pg_roles WHERE rolname='wfs_routed_app'");assert role=='f|f|f|f|f|t|t'
(E/'database-final-proof.json').write_text(json.dumps({'existingDiscoveryFixtureUnchangedSha256':hashlib.sha256(old.encode()).hexdigest(),'ownedPathAndMarkersVerified':True,'applicationRoleNoDdlOrAdministrativePrivileges':True,'applicationFeatureDmlAndSequenceUsage':True,'activeFeatureLocks':0,'activeMutationPermits':0,'operatingDataTouched':False,'newDedicatedWorkflowDatabase':d['database']},indent=2)+'\n')
for p in [E/'native-write-current/stop',E/'native-primary-recovery/stop',E/'native-multi-recovery/stop',E/'reference/stop']:p.touch()
deadline=time.monotonic()+35
while not all((E/n).exists() for n in ['native-write-current-shutdown.json','native-primary-recovery-shutdown.json','native-multi-recovery-shutdown.json','reference-live-shutdown.json']):
    assert time.monotonic()<deadline;time.sleep(.25)
with (E/'pg-shutdown.log').open('wb') as f:subprocess.run([str(B/'pg_ctl.exe'),'-D',d['data'],'-m','fast','-w','stop'],env=env,stdout=f,stderr=subprocess.STDOUT,check=True)
(E/'owned-shutdown.json').write_text(json.dumps({'ownedNativeExited':json.loads((E/'native-write-current-shutdown.json').read_text())['ownedNativeExited'],'ownedReferenceExited':json.loads((E/'reference-live-shutdown.json').read_text())['ownedReferenceExited'],'ownedPostgisStopped':True,'operatingDataTouched':False,'fixturesRetained':True},indent=2)+'\n');print('Final privilege/data/lease checks PASS; only owned Native/GeoServer/PostGIS stopped.')
