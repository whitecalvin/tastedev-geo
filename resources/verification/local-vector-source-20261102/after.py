"""Fresh fixed-reference HTTP checks on owned copies; no operating data/ports."""
from pathlib import Path
import base64,hashlib,json,os,shutil,socket,sqlite3,subprocess,time,urllib.request,urllib.error,urllib.parse,uuid
import psutil
R=Path.cwd();E=Path(__file__).resolve().parent;S=E/'private/after';S.mkdir(parents=True,exist_ok=False)
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
a=read(E/'artifact.json');exe=R/a['path'];assert sha(exe)==a['sha256']
data=S/'data';shutil.copytree(R/'packaging/sample-data',data);(S/'tmp').mkdir()
original={str(p.relative_to(R)):sha(p) for p in (R/'packaging/sample-data').rglob('*') if p.is_file()}
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
token=uuid.uuid4().hex;reader=uuid.uuid4().hex;env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))};env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=reader,GEOSERVER_RS_WATCH_DATA_DIR='false',TEMP=str(S/'tmp'),TMP=str(S/'tmp'),TMPDIR=str(S/'tmp'))
bases={'native':f'http://127.0.0.1:{port}','reference':read(E/'reference-live.json')['baseUrl']};auth={'native':'Bearer '+token,'reference':'Basic '+base64.b64encode(b'admin:geoserver').decode()};bodies=E/'after-bodies';bodies.mkdir()
class Cases(list):
 def append(self,value):
  super().append(value)
  (E/'after-progress.json').write_text(json.dumps({'cases':self,'nativeSha256':a['sha256'],'scope':'Completed scenario checkpoints; raw HTTP bodies retained. A failed assertion is not counted as a pass.'},indent=2)+'\n',encoding='utf-8',newline='\n')
cases=Cases()
def call(product,path,method='GET',authorization=None):
 req=urllib.request.Request(bases[product]+path,headers={'Authorization':authorization or auth[product]},method=method)
 try:
  with urllib.request.urlopen(req,timeout=45) as r:status,b=r.status,r.read()
 except urllib.error.HTTPError as e:status,b=e.code,e.read()
 assert str(S).encode() not in b and token.encode() not in b
 name=f'{len(list(bodies.iterdir())):04}-{product}.bin';(bodies/name).write_bytes(b)
 return status,b
def request(layer,version,schema=False):
 q={'SERVICE':'WFS','VERSION':version,'REQUEST':'DescribeFeatureType' if schema else 'GetFeature','TYPENAMES' if version=='2.0.0' else 'TYPENAME':layer}
 if not schema:q.update(OUTPUTFORMAT='application/json');q['COUNT' if version=='2.0.0' else 'MAXFEATURES']=1
 return '/wfs?'+urllib.parse.urlencode(q)
def equal_features(label,layer):
 for version in ['1.0.0','1.1.0','2.0.0']:
  values={}
  for product in bases:
   status,body=call(product,request(layer,version));assert status==200,(label,product,status,body[:200]);obj=json.loads(body);assert obj['type']=='FeatureCollection' and len(obj['features'])==1
   values[product]=obj['features']
  assert values['native']==values['reference'],(label,version)
  cases.append({'case':label,'version':version,'featuresEqual':True})
def blocked(label,layer):
 for version in ['1.0.0','1.1.0','2.0.0']:
  for schema in [False,True]:
   status,body=call('native',request(layer,version,schema));assert b'FeatureCollection' not in body and b'<xsd:schema' not in body and b'<xs:schema' not in body,(label,status,body[:250])
   assert b'Exception' in body or status>=400,(label,status,body[:250])
   cases.append({'case':label,'version':version,'schema':schema,'status':status,'staleResultBlocked':True})
def reload_both(label):
 for product in bases:assert call(product,'/rest/reload','POST')[0]==200,(label,product)
 cases.append({'case':label,'explicitReloadBoth':True})
def atomic_replace(source,replacement):
 assert source.resolve().is_relative_to(S.resolve()) and replacement.resolve().is_relative_to(S.resolve())
 import ctypes
 api=ctypes.WinDLL('kernel32',use_last_error=True);replace=api.ReplaceFileW
 replace.argtypes=[ctypes.c_wchar_p,ctypes.c_wchar_p,ctypes.c_wchar_p,ctypes.c_uint32,ctypes.c_void_p,ctypes.c_void_p];replace.restype=ctypes.c_int
 backup=source.with_name(source.name+'.prior-'+uuid.uuid4().hex)
 ctypes.set_last_error(0)
 if not replace(str(source),str(replacement),str(backup),0,None,None):raise ctypes.WinError(ctypes.get_last_error())
 assert sha(source)==sha(backup),'Same-byte replacement fixture must preserve bytes'

p=subprocess.Popen([str(exe)],env=env,stdout=(S/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 for _ in range(150):
  assert p.poll() is None
  try:
   if call('native','/health/ready')[0]==200:break
  except OSError:pass
  time.sleep(.25)
 else:raise RuntimeError('Native readiness')
 owned=psutil.Process(p.pid)
 assert Path(owned.exe()).resolve()==exe.resolve(),'Owned image must match the hash-verified development executable'
 assert any(c.laddr and c.laddr.ip=='127.0.0.1' and c.laddr.port==port and not c.raddr for c in owned.net_connections(kind='tcp')),'Listener address/port must belong to this owned child before reload actions'
 equal_features('initial-gpkg','ne:populated_places');equal_features('initial-shape','sf:archsites')
 # Change schema in both copies. Native must not query the new file through old metadata.
 for base in [data,E/'reference/data']:
  with sqlite3.connect(base/'data/ne/natural_earth.gpkg') as db:db.execute('ALTER TABLE populated_places ADD COLUMN lifecycle_new TEXT')
 blocked('gpkg-schema-change','ne:populated_places')
 ref_status,_=call('reference',request('ne:populated_places','2.0.0'));cases.append({'case':'reference-before-explicit-reload','status':ref_status,'nativePolicy':'Stricter fail-closed while source generation changed; no exact hot-replacement status parity claim.'})
 assert call('native','/rest/reload','POST','Bearer '+reader)[0]==403
 blocked('reader-cannot-refresh','ne:populated_places')
 reload_both('gpkg-reload');equal_features('reloaded-gpkg','ne:populated_places')
 for product in bases:
  status,b=call(product,request('ne:populated_places','2.0.0',True));assert status==200 and b'lifecycle_new' in b
 # Every file kind pins its own generation, even byte-identical atomic replacement.
 for extension in ['shp','dbf','shx','prj']:
  source=data/f'data/sf/archsites.{extension}';replacement=source.with_name(source.name+'.replacement')
  shutil.copy2(source,replacement);atomic_replace(source,replacement)
  blocked('shape-'+extension+'-replacement','sf:archsites')
  assert call('native','/rest/reload','POST')[0]==200
  equal_features('shape-'+extension+'-reload','sf:archsites')
 cpg=data/'data/sf/archsites.cpg';assert not cpg.exists();cpg.write_text('UTF-8',encoding='ascii')
 blocked('cpg-added','sf:archsites');assert call('native','/rest/reload','POST')[0]==200;equal_features('cpg-reload','sf:archsites')
 cpg.unlink();blocked('cpg-removed','sf:archsites');assert call('native','/rest/reload','POST')[0]==200
 shx=data/'data/sf/archsites.shx';saved=shx.read_bytes();shx.unlink();blocked('shx-missing','sf:archsites');shx.write_bytes(saved);assert call('native','/rest/reload','POST')[0]==200
 equal_features('final-shape','sf:archsites')
 # Disconnect an owned caller; a subsequent real request must still complete.
 with socket.create_connection(('127.0.0.1',port),timeout=5) as s:s.sendall(('GET '+request('ne:populated_places','2.0.0')+' HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer '+token+'\r\n\r\n').encode())
 assert call('native','/health/ready')[0]==200
 assert original=={n:sha(R/n) for n in original}
 (E/'after-results.json').write_text(json.dumps({'pass':True,'nativeSha256':a['sha256'],'cases':cases,'featurePairs':sum(bool(c.get('featuresEqual')) for c in cases),'blockedRequests':sum(bool(c.get('staleResultBlocked')) for c in cases),'originalFilesUnchanged':original,'ownedDisconnectRecovered':True,'operatingDataTouched':False,'scope':'Vector source generation/snapshot, schema, query and explicit reload; cancellation determinism is tested in Rust. No complete file-write, crash orphan reclamation or UI acceptance.'},indent=2)+'\n',encoding='utf-8',newline='\n');print('Current source lifecycle HTTP PASS',flush=True)
finally:
 p.terminate();p.wait(20);(E/'after-shutdown.json').write_text(json.dumps({'ownedNativeExited':p.poll() is not None,'fixturesRetained':True})+'\n');(E/'reference/stop').touch()
