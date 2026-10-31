from pathlib import Path
import base64,hashlib,json,os,shutil,socket,subprocess,sys,time,urllib.request,urllib.error,urllib.parse,uuid
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());tls=E/'private/tls';P=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';exe=R/json.loads((E/'artifact.json').read_text())['path'];state=E/'private'/('tls-http-'+(sys.argv[1] if len(sys.argv)>1 else 'initial'));data=state/'data';data.mkdir(parents=True);shutil.copytree(E/'reference/data/workspaces/qa',data/'workspaces/qa');(data/'wfs.xml').write_text('<wfs><enabled>true</enabled><serviceLevel>COMPLETE</serviceLevel></wfs>');bundle=tls/'http-roots.pem';shutil.copy2(tls/'ca1.crt',bundle)
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
base=f'http://127.0.0.1:{port}';token=uuid.uuid4().hex;env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_STATE_PATH=str(state/'state.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_WATCH_DATA_DIR='false',GEOSERVER_RS_ONLINE_RESOURCE=base+'/ows',POSTGIS_URL=f"host=localhost hostaddr=127.0.0.1 port={d['port']} user=life_app dbname=tastegeo_lifecycle_20261031 sslmode=require connect_timeout=2",TASTEGEO_POSTGIS_ROOT_CA=str(bundle))
env['GEOSERVER_RS_BEARER_TOKEN']=uuid.uuid4().hex
child=subprocess.Popen([str(exe)],env=env,stdout=(state/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW);cases=[]
def sql(q):return subprocess.check_output([str(P/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_lifecycle_20261031','-c',q],env=env,text=True).strip()
def rotate(cert,key):
    assert Path(sql("SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
    with (Path(d['data'])/'postgresql.conf').open('a') as f:f.write("\nssl_cert_file='"+cert.as_posix()+"'\nssl_key_file='"+key.as_posix()+"'\n")
    subprocess.run([str(P/'pg_ctl.exe'),'-D',d['data'],'reload'],stdout=subprocess.DEVNULL,check=True);time.sleep(.5)
def call(label,expected):
    req=urllib.request.Request(base+'/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=qa:points&OUTPUTFORMAT=application/json',headers={'Authorization':'Bearer '+token});start=time.monotonic()
    try:
        with urllib.request.urlopen(req,timeout=10) as r:status=r.status;b=r.read()
    except urllib.error.HTTPError as e:status=e.code;b=e.read()
    try:ok=json.loads(b).get('type')=='FeatureCollection'
    except ValueError:ok=False
    assert ok==expected,(label,status)
    (E/(label+'.bin')).write_bytes(b);cases.append({'case':label,'success':ok,'status':status,'elapsedMs':round((time.monotonic()-start)*1000),'sha256':hashlib.sha256(b).hexdigest()});print(label,'PASS',flush=True)
try:
    for _ in range(160):
        assert child.poll() is None
        try:
            if urllib.request.urlopen(base+'/health/ready',timeout=1).status==200:break
        except OSError:pass
        time.sleep(.1)
    else:raise RuntimeError('owned TLS server readiness')
    before=sql("SELECT md5(json_agg(t)::text) FROM (SELECT id,name,ST_AsEWKB(geom)::text FROM sandbox.points ORDER BY id)t")
    call('http-tls-trusted',True)
    rotate(tls/'next.crt',tls/'next.key');call('http-tls-rotated-untrusted',False)
    staged=tls/'http-staged.pem';staged.write_bytes((tls/'ca1.crt').read_bytes()+(tls/'ca2.crt').read_bytes());os.replace(staged,bundle);call('http-tls-rotated-overlap',True)
    bundle.write_text('invalid CA file');call('http-tls-invalid-bundle',False)
    shutil.copy2(tls/'ca2.crt',bundle);call('http-tls-restored-bundle',True)
    assert before==sql("SELECT md5(json_agg(t)::text) FROM (SELECT id,name,ST_AsEWKB(geom)::text FROM sandbox.points ORDER BY id)t")
    (E/'tls-http-results.json').write_text(json.dumps({'cases':cases,'sameNativeProcess':True,'dataUnchanged':True,'nativeSha256':hashlib.sha256(exe.read_bytes()).hexdigest()},indent=2)+'\n')
finally:
    rotate(tls/'server.crt',tls/'server.key');child.terminate()
    try:child.wait(20)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (E/'tls-http-shutdown.json').write_text(json.dumps({'ownedNativeExited':child.poll() is not None,'ownedDatabaseCertificateRestored':True})+'\n')
