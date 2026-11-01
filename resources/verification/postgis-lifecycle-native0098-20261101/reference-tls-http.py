from pathlib import Path
import base64,hashlib,json,os,subprocess,sys,time,urllib.request,urllib.error,xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());tls=E/'private/tls';root=E/'private/reference-appdata/postgresql/root.crt';base=json.loads((E/'reference-tls-live.json').read_text())['baseUrl'];auth='Basic '+base64.b64encode(b'admin:geoserver').decode();P=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';records=[]
def call(path,method='GET',body=None):
    req=urllib.request.Request(base+path,data=json.dumps(body).encode() if body is not None else None,headers={'Authorization':auth,'Content-Type':'application/json'},method=method)
    try:
        with urllib.request.urlopen(req,timeout=15) as r:return r.status,r.read()
    except urllib.error.HTTPError as e:return e.code,e.read()
def sql(q):return subprocess.check_output([str(P/'psql.exe'),'-X','-At','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_lifecycle_20261031','-c',q],text=True).strip()
def reload():assert call('/rest/reload','POST')[0]==200
def host(name):
    params={'host':name,'port':str(d['port']),'database':'tastegeo_lifecycle_20261031','user':'life_app','dbtype':'postgis','schema':'sandbox','SSL mode':'VERIFY_FULL','Expose primary keys':'true','validate connections':'true','min connections':'0','max connections':'2','Connection timeout':'2'}
    assert call('/rest/workspaces/qa/datastores/life.json','PUT',{'dataStore':{'connectionParameters':params}})[0]==200;reload()
def rotate(cert,key):
    assert Path(sql("SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
    with (Path(d['data'])/'postgresql.conf').open('a') as f:f.write("\nssl_cert_file='"+cert.as_posix()+"'\nssl_key_file='"+key.as_posix()+"'\n")
    subprocess.run([str(P/'pg_ctl.exe'),'-D',d['data'],'reload'],stdout=subprocess.DEVNULL,check=True);time.sleep(.5)
def query(label,expected):
    log=E/'reference-tls/server.log';offset=log.stat().st_size;start=time.monotonic();status,b=call('/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=qa:points&OUTPUTFORMAT=application/json')
    try:j=json.loads(b);ok=j.get('type')=='FeatureCollection'
    except ValueError:j=None;ok=False
    assert ok==expected,(label,status,b[:150]);(E/('reference-'+label+'.bin')).write_bytes(b)
    rec={'case':label,'success':ok,'status':status,'elapsedMs':round((time.monotonic()-start)*1000),'sha256':hashlib.sha256(b).hexdigest()}
    if expected:
        n=json.loads((E/'http-tls-trusted.bin').read_bytes());assert j['features']==n['features'];rec['nativeFeaturesEqual']=True
    else:
        with log.open('rb') as f:f.seek(offset);diagnostic=f.read().lower()
        rec['actualTlsFailure']=any(x in diagnostic for x in [b'pkix',b'could not be verified',b'pgjdbchostnameverifier',b'sslhandshakeexception',b'certificateexception'])
        assert rec['actualTlsFailure'],'Failure must be TLS, not missing datastore parameters'
    records.append(rec);print(label,'PASS',flush=True)
    (E/'reference-tls-http-progress.json').write_text(json.dumps(records,indent=2)+'\n')
before=sql("SELECT md5(json_agg(t)::text) FROM (SELECT id,name,ST_AsEWKB(geom)::text FROM sandbox.points ORDER BY id)t")
try:
    if '--resume=ca' in sys.argv:records[:]=json.loads((E/'reference-tls-http-progress.json').read_text())
    else:
        host('localhost')
        query('tls-trusted',True);host('127.0.0.1');query('tls-hostname-mismatch',False)
    root.write_bytes((tls/'ca2.crt').read_bytes());host('localhost');query('tls-untrusted-ca',False)
    root.write_bytes((tls/'ca1.crt').read_bytes());reload();query('tls-restored-ca',True)
    rotate(tls/'next.crt',tls/'next.key');reload();query('tls-rotated-old-ca',False)
    root.write_bytes((tls/'ca1.crt').read_bytes()+(tls/'ca2.crt').read_bytes());reload();query('tls-rotated-overlap',True)
finally:
    rotate(tls/'server.crt',tls/'server.key');root.write_bytes((tls/'ca1.crt').read_bytes());host('localhost')
assert before==sql("SELECT md5(json_agg(t)::text) FROM (SELECT id,name,ST_AsEWKB(geom)::text FROM sandbox.points ORDER BY id)t")
(E/'reference-tls-http-results.json').write_text(json.dumps({'cases':records,'dataUnchanged':True,'scope':'Actual owned GeoServer3.x servlet WFS with VERIFY_FULL. Reload explicitly disposes cached JDBC pools between trust/config changes. Native creates dedicated request connections and reloads process CA at acquisition.'},indent=2)+'\n')
