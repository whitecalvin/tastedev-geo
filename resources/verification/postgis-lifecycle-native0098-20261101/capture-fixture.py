from pathlib import Path
import hashlib,json,os,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());B=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))}
def sql(q,user='life_owner'):
 return subprocess.check_output([str(B/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U',user,'-d','tastegeo_lifecycle_20261031','-c',q],env=env,text=True).strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
rows=sql("SELECT json_agg(t) FROM (SELECT id,name,ST_AsEWKB(geom)::text geom FROM sandbox.points ORDER BY id)t",'life_app')
role=json.loads(sql("SELECT row_to_json(t) FROM (SELECT rolname,rolsuper,rolcreatedb,rolcreaterole,rolbypassrls FROM pg_roles WHERE rolname=current_user)t",'life_app'))
assert not any(role[k] for k in ['rolsuper','rolcreatedb','rolcreaterole','rolbypassrls'])
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
record={'rowSha256':hashlib.sha256(rows.encode()).hexdigest(),'rows':json.loads(rows),'identityAndMarkerChecked':True,'ordinaryRole':role,'postgresVersion':sql('SELECT version()'),'postgisVersion':sql('SELECT postgis_full_version()'),'tools':{(B/n).relative_to(R).as_posix():sha(B/n) for n in ['pg_ctl.exe','postgres.exe','psql.exe','initdb.exe']},'oldClusterUsed':False,'operatingDataTouched':False}
(E/'fixture-before.json').write_text(json.dumps(record,indent=2)+'\n')
print('Owned new cluster identity, minimum role, initial rows and tool hashes captured.')
