from pathlib import Path
import hashlib,json,os,shutil,socket,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;P=R/'resources/verification/postgis-lifecycle-20261031';B=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
private=E/'private';private.mkdir(exist_ok=True);(private/'tmp').mkdir(exist_ok=True);assert not (private/'pgdata').exists();env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};env.update(TEMP=str(private/'tmp'),TMP=str(private/'tmp'),TMPDIR=str(private/'tmp'),LC_ALL='C')
d=json.loads((P/'private/environment.json').read_text());source=Path(d['data']);assert source.resolve()==(P/'private/pgdata').resolve() and not (source/'postmaster.pid').exists()
assert json.loads((P/'owned-shutdown.json').read_text())['ownedPostgisStopped']
status=subprocess.run([str(B/'pg_ctl.exe'),'-D',str(source),'status'],env=env,capture_output=True);assert status.returncode==3
control_bytes=subprocess.check_output([str(B/'pg_controldata.exe'),'-D',str(source)],env=env)
try:control=control_bytes.decode('utf-8')
except UnicodeDecodeError:control=control_bytes.decode('cp949')
assert 'Database cluster state:               shut down' in control
(private/'original-control-status.bin').write_bytes(control_bytes)
files=[p for p in source.rglob('*') if p.is_file()]
assert all(not p.is_symlink() and not p.is_junction() for p in source.rglob('*'))
before={p.relative_to(source).as_posix():sha(p) for p in files};dest=private/'pgdata';shutil.copytree(source,dest)
tls=private/'tls';tls.mkdir()
for name in ['server.crt','server.key']:
 src=P/'private/tls'/name;assert src.resolve().is_relative_to((P/'private').resolve());shutil.copy2(src,tls/name);assert sha(src)==sha(tls/name)
assert not (source/'postmaster.pid').exists() and all(sha(source/n)==h and sha(dest/n)==h for n,h in before.items())
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
d.update(data=str(dest),port=port);(private/'environment.json').write_text(json.dumps(d,indent=2)+'\n',encoding='utf-8',newline='\n')
(private/'source-copy-manifest.json').write_text(json.dumps({'source':str(source),'files':before},indent=2)+'\n',encoding='utf-8',newline='\n')
with (E/'pg-start.log').open('wb') as log:subprocess.run([str(B/'pg_ctl.exe'),'-D',str(dest),'-o',f'-p {port} -c listen_addresses=127.0.0.1 -c data_directory={dest.as_posix()} -c ssl_cert_file={(tls/"server.crt").as_posix()} -c ssl_key_file={(tls/"server.key").as_posix()}','-l',str(private/'postgres.log'),'-w','start'],env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
base=[str(B/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(port),'-U','life_owner']
def sql(db,q):return subprocess.check_output(base+['-d',db,'-c',q],env=env,text=True).strip()
assert Path(sql('tastegeo_lifecycle_20261031',"SELECT current_setting('data_directory')")).resolve()==dest.resolve()
assert sql('tastegeo_lifecycle_20261031','SELECT marker FROM public.test_environment')==d['marker']
assert sql('tastegeo_discovery_20261031',"SELECT string_agg(id::text,',' ORDER BY id) FROM discovery.included")=='7,8'
d['before']=sql('tastegeo_discovery_20261031',"SELECT json_agg(t) FROM (SELECT id,label,ST_AsEWKB(geom)::text geom FROM discovery.included ORDER BY id)t")
d['discoveryUrl']=f"host=127.0.0.1 port={port} dbname=tastegeo_discovery_20261031 user=store_app sslmode=disable";(private/'environment.json').write_text(json.dumps(d,indent=2)+'\n',encoding='utf-8',newline='\n')
(E/'environment-check.json').write_text(json.dumps({'ownedSourceStoppedAndControlStateVerified':True,'sourceClusterFilesUnchanged':len(before),'sourceCopyManifestPrivate':True,'ownedClonePathAndMarkerVerified':True,'minimumRole':'ordinary store_app','fixtureIds':[7,8],'beforeSha256':hashlib.sha256(d['before'].encode()).hexdigest(),'operatingConnectionsUsed':False,'originalClusterStartedOrModified':False},indent=2)+'\n',encoding='utf-8',newline='\n')
print(json.dumps({'ownedCloneReady':True,'sourceFilesPreserved':len(before),'originalClusterUntouched':True}),flush=True)
