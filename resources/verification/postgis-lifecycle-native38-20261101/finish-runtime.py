from pathlib import Path
import hashlib,json,os,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());P=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};cmd=[str(P/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_lifecycle_20261031','-c']
def sql(q):return subprocess.check_output(cmd+[q],env=env,text=True).strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
rows=sql("SELECT json_agg(t) FROM (SELECT id,name,ST_AsEWKB(geom)::text geom FROM sandbox.points ORDER BY id)t");h=hashlib.sha256(rows.encode()).hexdigest();assert h==json.loads((E/'fixture-before.json').read_text())['rowSha256']
assert Path(sql("SELECT current_setting('ssl_cert_file')")).resolve()==(E/'private/tls/server.crt').resolve()
(E/'fixture-after.json').write_text(json.dumps({'rowSha256':h,'dataUnchanged':True,'ownedIdentityChecked':True,'originalOwnedCertificateRestored':True,'operatingDataTouched':False},indent=2)+'\n')
subprocess.run([__import__('sys').executable,'-B',str(E/'shutdown.py')],env=env,check=True)
