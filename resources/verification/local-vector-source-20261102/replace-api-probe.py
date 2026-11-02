"""Fresh fixed-reference HTTP checks on owned copies; no operating data/ports."""
from pathlib import Path
import base64,hashlib,json,os,shutil,socket,sqlite3,subprocess,time,urllib.request,urllib.error,urllib.parse,uuid
import psutil
R=Path.cwd();E=Path(__file__).resolve().parent;S=E/'private/replace-probe';S.mkdir(parents=True,exist_ok=False)
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
a=read(E/'artifact.json');exe=R/a['path'];assert sha(exe)==a['sha256']
data=S/'data';shutil.copytree(R/'packaging/sample-data',data);(S/'tmp').mkdir()
original={str(p.relative_to(R)):sha(p) for p in (R/'packaging/sample-data').rglob('*') if p.is_file()}
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
token=uuid.uuid4().hex;reader=uuid.uuid4().hex;env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))};env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=reader,GEOSERVER_RS_WATCH_DATA_DIR='false',TEMP=str(S/'tmp'),TMP=str(S/'tmp'),TMPDIR=str(S/'tmp'))
bases={'native':f'http://127.0.0.1:{port}','reference':read(E/'reference-live.json')['baseUrl']};auth={'native':'Bearer '+token,'reference':'Basic '+base64.b64encode(b'admin:geoserver').decode()};bodies=E/'replace-probe-bodies';bodies.mkdir()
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
p=subprocess.Popen([str(exe)],env=env,stdout=(S/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 for _ in range(150):
  try:
   if call('native','/health/ready')[0]==200:break
  except OSError:pass
  time.sleep(.25)
 source=data/'data/sf/archsites.shp';replacement=source.with_name(source.name+'.replacement');backup=source.with_name(source.name+'.backup')
 assert source.resolve().is_relative_to(S.resolve())
 shutil.copy2(source,replacement)
 import ctypes
 api=ctypes.WinDLL('kernel32',use_last_error=True);replace=api.ReplaceFileW
 replace.argtypes=[ctypes.c_wchar_p,ctypes.c_wchar_p,ctypes.c_wchar_p,ctypes.c_uint32,ctypes.c_void_p,ctypes.c_void_p];replace.restype=ctypes.c_int
 result=replace(str(source),str(replacement),str(backup),0,None,None)
 record={'replaceFileW':bool(result),'winError':ctypes.get_last_error(),'nativeSha256':a['sha256']}
 if result:
  status,body=call('native',request('sf:archsites','2.0.0',True));record.update(schemaStatus=status,oldSchemaBlocked=b'Exception' in body)
 (E/'replace-api-probe.json').write_text(json.dumps(record,indent=2)+'\n');print(json.dumps(record),flush=True)
finally:p.terminate();p.wait(20)
