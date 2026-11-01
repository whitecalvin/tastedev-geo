from pathlib import Path
import base64,hashlib,json,os,shutil,subprocess,time,urllib.request,urllib.error,urllib.parse
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());tls=E/'private/tls';P=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';java=Path('C:/Users/whitecalvin/.jdks/jdk-21.0.2/bin/java.exe');cp=os.pathsep.join([str(R/'target/lifecycle-java'),str(R/'resources/verification/reference3-runtime-20261030/runtime/WEB-INF/lib/postgresql-42.7.13.jar')]);results=[]
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};env.update(CARGO_TARGET_DIR=str(R/'target/release-gate'),CARGO_BUILD_JOBS='2',TASTEGEO_LIFECYCLE_MARKER=d['marker'])
def sql(q):return subprocess.check_output([str(P/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_lifecycle_20261031','-c',q],env=env,text=True).strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
before=sql("SELECT md5(json_agg(t)::text) FROM (SELECT id,name,ST_AsEWKB(geom)::text FROM sandbox.points ORDER BY id)t")
bundle=tls/'client-roots.pem';shutil.copy2(tls/'ca1.crt',bundle)
def probe(name,host,ca,expected,mode='debug'):
    opts={'sslmode':'verify-full','sslrootcert':str(ca),'loginTimeout':'2','connectTimeout':'1','socketTimeout':'3'}
    url=f"jdbc:postgresql://{host}:{d['port']}/tastegeo_lifecycle_20261031?"+urllib.parse.urlencode(opts)
    out=subprocess.check_output([str(java),'-cp',cp,'LifeProbe','cancel',url],env=env,text=True,stderr=subprocess.DEVNULL);j=json.loads(out);assert j['connected']==expected,(name,j)
    if expected:assert j['cancelState']=='57014' and j['followup']
    elif name=='hostname-mismatch':assert j['sqlState']=='08006' and sql('SELECT marker FROM public.test_environment')==d['marker'],(name,j)
    else:assert j['tlsFailure'],(name,j)
    native=env|{'TASTEGEO_LIFECYCLE_TLS_URL':f"host={host} hostaddr=127.0.0.1 port={d['port']} user=life_app dbname=tastegeo_lifecycle_20261031 sslmode=require connect_timeout=2",'TASTEGEO_LIFECYCLE_TLS_SUCCESS':str(expected).lower(),'TASTEGEO_POSTGIS_ROOT_CA':str(ca)}
    with (E/(name+'-'+mode+'.log')).open('wb') as f:subprocess.run(['cargo','test','-p','tastegeo-store-postgis',*(['--release'] if mode=='release' else []),'--test','isolated_tls','--','--ignored','--test-threads=1'],env=native,stdout=f,stderr=subprocess.STDOUT,check=True)
    results.append({'case':name,'mode':mode,'nativeExpectedConnected':expected,'nativePassed':True,'referenceJdbc':j,'negativeClassification':'hostname after trusted positive control with live owned DB' if name=='hostname-mismatch' else ('typed TLS failure' if not expected else None)});print(name,mode,'PASS',flush=True)
for mode in ['debug','release']:
    probe('trusted-localhost','localhost',bundle,True,mode)
    probe('hostname-mismatch','127.0.0.1',bundle,False,mode)
    probe('untrusted-ca','localhost',tls/'ca2.crt',False,mode)
def rotate(cert,key):
    assert sql('SELECT marker FROM public.test_environment')==d['marker']
    with (Path(d['data'])/'postgresql.conf').open('a') as f:f.write("\nssl_cert_file='"+cert.as_posix()+"'\nssl_key_file='"+key.as_posix()+"'\n")
    subprocess.run([str(P/'pg_ctl.exe'),'-D',d['data'],'reload'],env=env,stdout=subprocess.DEVNULL,check=True);time.sleep(.5)
try:
    rotate(tls/'next.crt',tls/'next.key')
    probe('rotated-old-root-rejected','localhost',bundle,False)
    staged=tls/'staged.pem';staged.write_bytes((tls/'ca1.crt').read_bytes()+(tls/'ca2.crt').read_bytes());os.replace(staged,bundle)
    probe('rotated-overlap-roots','localhost',bundle,True)
finally:rotate(tls/'server.crt',tls/'server.key')
assert before==sql("SELECT md5(json_agg(t)::text) FROM (SELECT id,name,ST_AsEWKB(geom)::text FROM sandbox.points ORDER BY id)t")
(E/'tls-results.json').write_text(json.dumps({'cases':results,'dataUnchanged':True,'osTrustStoreChanged':False,'reference':'Exact pgJDBC42.7.13 from frozen GeoServer3.x runtime; positive TLS/cancel probes are JDBC, not servlet HTTP','rotation':'Owned DB certificate reload; next connections read atomically replaced process CA bundle. Existing sessions are not forcibly disconnected.'},indent=2)+'\n')
