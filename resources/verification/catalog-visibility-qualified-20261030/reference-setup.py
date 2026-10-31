import os,json,shutil,subprocess,socket,time,urllib.request,urllib.error,base64
from pathlib import Path
r=Path('/mnt/data/build/tastegeo-catalog-visibility-20261030');os.environ['TMPDIR']=str(r)
data=r/'reference-data';runtime=r/'runtime'
assert not (r/'process.json').exists(), 'Existing owned run must be inspected before reuse'
if not data.exists():shutil.copytree('/mnt/data/build/tastegeo-style-scope-20261024/reference-data',data)
if not runtime.exists():shutil.copytree('/mnt/data/build/tastegeo-map-interaction-20261023/runtime',runtime,ignore=shutil.ignore_patterns('logs','temp','work','data_dir','data','*.log'))
(data/'security/layers.properties').write_text('*.*.r=*\n*.*.w=ROLE_ADMINISTRATOR\nne.countries.r=ROLE_LOCKED\nmode=HIDE\n')
tmp=r/'java-tmp';tmp.mkdir(exist_ok=True)
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
cmd=['/usr/lib/jvm/java-21-openjdk-amd64/bin/java','-Xmx1024m','-Djava.awt.headless=true','-Djava.io.tmpdir='+str(tmp),'-DGEOSERVER_DATA_DIR='+str(data),'-jar','start.jar','jetty.http.host=127.0.0.1','jetty.http.port='+str(port)]
log=(r/'reference.log').open('ab');p=subprocess.Popen(cmd,cwd=runtime,env=os.environ.copy(),stdin=subprocess.DEVNULL,stdout=log,stderr=log,start_new_session=True)
(r/'process.json').write_text(json.dumps({'pid':p.pid,'port':port,'command':cmd,'cwd':str(runtime)}))
base=f'http://127.0.0.1:{port}/geoserver'
admin='Basic '+base64.b64encode(b'admin:geoserver').decode()
def call(path,method='GET',body=None,auth=admin):
 headers={'content-type':'application/json'}
 if auth:headers['Authorization']=auth
 req=urllib.request.Request(base+path,data=json.dumps(body).encode() if body is not None else None,headers=headers,method=method)
 try:
  with urllib.request.urlopen(req,timeout=60) as v:return v.status,dict(v.headers),v.read()
 except urllib.error.HTTPError as e:return e.code,dict(e.headers),e.read()
for i in range(180):
 if p.poll() is not None:raise RuntimeError('Owned GeoServer exited')
 try:
  status,headers,body=call('/rest/about/version.json')
  if status==200:break
 except (OSError,TimeoutError):pass
 time.sleep(1)
else:raise RuntimeError('Owned readiness timeout')
version=json.loads(body);(r/'version.json').write_text(json.dumps(version))
status,_,_=call('/rest/security/usergroup/users','POST',{'user':{'userName':'visibility_reader','password':'isolated-visibility-reader','enabled':True}})
assert status in [201,409],status
reader='Basic '+base64.b64encode(b'visibility_reader:isolated-visibility-reader').decode()
queries={
'wmsCapabilities':'/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetCapabilities',
'wfsCapabilities':'/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetCapabilities',
'describePrivate':'/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=DescribeFeatureType&TYPENAMES=ne:countries',
'featuresPrivate':'/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=ne:countries&COUNT=1&OUTPUTFORMAT=application/json',
'mapPrivate':'/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ne:countries&STYLES=&CRS=EPSG:4326&BBOX=-90,-180,90,180&WIDTH=32&HEIGHT=32&FORMAT=image/png',
'restList':'/rest/layers.json','restPrivate':'/rest/layers/ne:countries.json'}
results=[]
for mode in ['HIDE','CHALLENGE','MIXED']:
 status,_,_=call('/rest/security/acl/catalog.json','PUT',{'mode':mode});assert status==200,(mode,status)
 for actor,auth in [('anonymous',None),('reader',reader),('admin',admin)]:
  for name,path in queries.items():
   status,headers,body=call(path,auth=auth);text=body.decode('utf-8',errors='replace');out=r/'responses'/mode/actor;out.mkdir(parents=True,exist_ok=True);(out/(name+'.bin')).write_bytes(body)
   import re,hashlib
   results.append({'mode':mode,'actor':actor,'case':name,'status':status,'challenge':headers.get('WWW-Authenticate',headers.get('Www-Authenticate')),'privateListed':'ne:countries' in text,'exceptionCodes':re.findall(r'(?:exceptionCode|code)="([^"]+)"',text),'sha256':hashlib.sha256(body).hexdigest()})
(r/'reference-results.json').write_text(json.dumps({'cases':results,'port':port,'version':version},indent=2));print(json.dumps({'pid':p.pid,'port':port,'cases':len(results),'versionBound':'2.27.1' in json.dumps(version)}))
