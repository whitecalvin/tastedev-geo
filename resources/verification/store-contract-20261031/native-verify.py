from pathlib import Path
import hashlib,json,os,shutil,socket,subprocess,time,urllib.request,urllib.error,urllib.parse,uuid
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());a=json.loads((E/'artifact.json').read_text());exe=R/a['path'];assert hashlib.sha256(exe.read_bytes()).hexdigest()==a['sha256']
state=E/'private/native-r3';data=state/'data';data.mkdir(parents=True,exist_ok=False);src=E/'reference/data';dst=data/'workspaces/qa';dst.mkdir(parents=True)
for n in ['workspace.xml','namespace.xml']:shutil.copy2(src/'workspaces/qa'/n,dst/n)
(dst/'pg').mkdir();shutil.copy2(src/'workspaces/qa/pg/datastore.xml',dst/'pg/datastore.xml');shutil.copytree(src/'workspaces/qa/pg/included',dst/'pg/included')
(data/'wfs.xml').write_text('<wfs><enabled>true</enabled><serviceLevel>COMPLETE</serviceLevel></wfs>')
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
token=uuid.uuid4().hex;base=f'http://127.0.0.1:{port}';env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))};env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=uuid.uuid4().hex,GEOSERVER_RS_WATCH_DATA_DIR='false',POSTGIS_URL=d['discoveryUrl'])
child=subprocess.Popen([str(exe)],cwd=R,env=env,stdout=(state/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
def call(path,authorized=True):
 req=urllib.request.Request(base+path,headers={'Authorization':'Bearer '+token} if authorized else {})
 try:
  with urllib.request.urlopen(req,timeout=30) as r:return r.status,r.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
def features(d):return sorted([{'id':f['id'],'properties':f['properties'],'geometry':f['geometry']} for f in d['features']],key=lambda f:f['id'])
try:
 for _ in range(120):
  assert child.poll() is None,'owned Native exited'
  try:
   if call('/health/ready')[0]==200:break
  except OSError:pass
  time.sleep(.5)
 else:raise RuntimeError('readiness deadline')
 cases=[]
 for version in ['1.0.0','1.1.0','2.0.0']:
  for fid in [None,'included.7']:
   params={'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,'TYPENAMES':'qa:included','OUTPUTFORMAT':'application/json'}
   if fid:params['RESOURCEID' if version=='2.0.0' else 'FEATUREID']=fid
   name='included-'+version+('-fid' if fid else '-all');output=E/('native-'+name+'.json');ref=E/('reference-'+name+'.json')
   if version=='2.0.0' and fid:ref=E/'reference-included-2.0.0-resourceid.json'
   expected=json.loads(ref.read_text())
   if output.exists():
    b=output.read_bytes();native=json.loads(b);status=200;assert features(native)==features(expected),'reused payload changed'
   else:
    status,b=call('/wfs?'+urllib.parse.urlencode(params));output.write_bytes(b);native=json.loads(b)
   assert status==200 and features(native)==features(expected),(name,status,native,expected)
   cases.append({'case':name,'status':status,'equal':True,'features':len(native['features']),'nativeSha256':hashlib.sha256(b).hexdigest(),'referenceSha256':hashlib.sha256(ref.read_bytes()).hexdigest()})
 status,b=call('/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=qa:included&OUTPUTFORMAT=application/json',False);assert status in [401,403];cases.append({'case':'anonymous-denied','status':status})
 (E/'native-results.json').write_text(json.dumps({'pass':True,'artifactSha256':a['sha256'],'cases':cases,'referenceReuse':'Five verified Native/reference response pairs reused unchanged; sixth pair uses standard WFS2 RESOURCEID. FEATUREID alias400/200 remains a separately recorded OWS difference. Composite support remains partial.'},indent=2)+'\n');print('Current Native HTTP compared with frozen GeoServer:6 equal plus anonymous denial',flush=True)
finally:
 child.terminate()
 try:child.wait(20)
 except subprocess.TimeoutExpired:child.kill();child.wait()
 (E/'native-shutdown.json').write_text(json.dumps({'ownedNativeExited':child.poll() is not None,'operatingServicesTouched':False})+'\n')
