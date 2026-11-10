from pathlib import Path
import base64,hashlib,json,os,shutil,socket,subprocess,time,urllib.error,urllib.parse,urllib.request,uuid
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());artifact=json.loads((E/'artifact-reuse.json').read_text());exe=R/artifact['path'];assert hashlib.sha256(exe.read_bytes()).hexdigest()==artifact['sha256'];deadline=time.monotonic()+180
while not (E/'reference-live.json').exists():
    assert time.monotonic()<deadline;time.sleep(.25)
reference=json.loads((E/'reference-live.json').read_text())['baseUrl'];refauth='Basic '+base64.b64encode(b'admin:geoserver').decode();cases=[];setup=[]
def call(base,path,auth=None,method='GET',body=None):
    headers={'Content-Type':'application/json'}
    if auth:headers['Authorization']=auth
    req=urllib.request.Request(base+path,data=json.dumps(body).encode() if body is not None else None,headers=headers,method=method)
    try:
        with urllib.request.urlopen(req,timeout=30) as r:return r.status,dict(r.headers),r.read()
    except urllib.error.HTTPError as e:return e.code,dict(e.headers),e.read()
params={'host':'127.0.0.1','port':str(d['port']),'database':'tastegeo_discovery_20261031','user':'store_app','dbtype':'postgis','schema':'discovery','SSL mode':'DISABLE','Expose primary keys':'true','validate connections':'true','min connections':'0','max connections':'2'}
for path,method,body in [('/rest/workspaces','POST',{'workspace':{'name':'qa'}}),('/rest/namespaces/qa.json','PUT',{'namespace':{'prefix':'qa','uri':'urn:qa'}}),('/rest/workspaces/qa/datastores','POST',{'dataStore':{'name':'pg','connectionParameters':params}}),('/rest/workspaces/qa/datastores/pg/featuretypes','POST',{'featureType':{'name':'included','nativeName':'included','srs':'EPSG:4326','enabled':True}})]:
    status,h,b=call(reference,path,refauth,method,body);setup.append({'path':path,'status':status});assert status in [200,201],(path,status)
(E/'reference-setup.json').write_text(json.dumps(setup,indent=2)+'\n')
state=E/'private/native';data=state/'data';dst=data/'workspaces/qa';dst.mkdir(parents=True,exist_ok=False);src=E/'reference/data/workspaces/qa'
for n in ['workspace.xml','namespace.xml']:shutil.copy2(src/n,dst/n)
shutil.copytree(src/'pg',dst/'pg');(data/'security').mkdir();shutil.copy2(E/'reference/data/security/layers.properties',data/'security/layers.properties');(data/'wfs.xml').write_text('<wfs><enabled>true</enabled><serviceLevel>COMPLETE</serviceLevel></wfs>')
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
native=f'http://127.0.0.1:{port}';token=uuid.uuid4().hex;env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=uuid.uuid4().hex,GEOSERVER_RS_WATCH_DATA_DIR='false',GEOSERVER_RS_ONLINE_RESOURCE=native+'/ows',POSTGIS_URL=d['discoveryUrl']);env.update(TEMP=str(E/'private/tmp'),TMP=str(E/'private/tmp'),TMPDIR=str(E/'private/tmp'));child=subprocess.Popen([str(exe)],env=env,stdout=(state/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
def features(body):return sorted([{'id':f['id'],'properties':f['properties'],'geometry':f['geometry']} for f in body['features']],key=lambda f:f['id'])
try:
    for _ in range(150):
        assert child.poll() is None,'owned Native exited'
        try:
            if call(native,'/health/ready')[0]==200:break
        except OSError:pass
        time.sleep(.1)
    else:raise RuntimeError('Native readiness deadline')
    for version in ['1.0.0','1.1.0','2.0.0']:
        for fid in [False,True]:
            query={'SERVICE':'WFS','VERSION':version,'REQUEST':'GetFeature','TYPENAMES' if version=='2.0.0' else 'TYPENAME':'qa:included','OUTPUTFORMAT':'application/json'}
            if fid:query['RESOURCEID' if version=='2.0.0' else 'FEATUREID']='included.7'
            path='/wfs?'+urllib.parse.urlencode(query);name=version+('-fid' if fid else '-all');records={};values={}
            for product,base,auth in [('native',native,'Bearer '+token),('reference',reference,refauth)]:
                status,h,b=call(base,path,auth);(E/(product+'-'+name+'.bin')).write_bytes(b);assert status==200,(name,product,status);obj=json.loads(b);assert obj['type']=='FeatureCollection';values[product]=features(obj);assert [x['id'] for x in values[product]]==(['included.7'] if fid else ['included.7','included.8']);records[product]={'status':status,'mime':h.get('Content-Type',h.get('content-type')),'sha256':hashlib.sha256(b).hexdigest(),'features':values[product],'metadata':{k:obj[k] for k in ['numberMatched','numberReturned','totalFeatures','crs'] if k in obj}}
            assert values['native']==values['reference'],name;assert records['native']['metadata']==records['reference']['metadata'],name;cases.append({'case':name,'request':path,'equal':True,'products':records});(E/'progress.json').write_text(json.dumps(cases,indent=2)+'\n');print(name,'equal',flush=True)
        query={'SERVICE':'WFS','VERSION':version,'REQUEST':'GetFeature','TYPENAMES' if version=='2.0.0' else 'TYPENAME':'qa:included','OUTPUTFORMAT':'application/json'};path='/wfs?'+urllib.parse.urlencode(query);records={}
        for product,base in [('native',native),('reference',reference)]:
            status,h,b=call(base,path);(E/(product+'-'+version+'-anonymous.bin')).write_bytes(b);assert status==401,(version,product,status);assert b'included.7' not in b and b'included.8' not in b;records[product]={'status':status,'sha256':hashlib.sha256(b).hexdigest(),'featureDataAbsent':True,'challenge':h.get('WWW-Authenticate',h.get('www-authenticate'))}
        cases.append({'case':version+'-anonymous','request':path,'denied':True,'sameStatus':records['native']['status']==records['reference']['status'],'products':records});(E/'progress.json').write_text(json.dumps(cases,indent=2)+'\n');print(version,'anonymous denied',flush=True)
    (E/'results.json').write_text(json.dumps({'pass':True,'nativeSha256':artifact['sha256'],'equalFeaturePairs':6,'anonymousDenialPairs':3,'cases':cases,'scope':'Primary key/FID, full attribute and geometry values, cardinality and data-denial. Raw metadata preserved; not full JSON/schema/alias/composite parity.'},indent=2)+'\n')
finally:
    child.terminate()
    try:child.wait(20)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (E/'native-shutdown.json').write_text(json.dumps({'ownedNativeExited':child.poll() is not None,'operatingDataTouched':False,'fixturesRetained':True})+'\n')
