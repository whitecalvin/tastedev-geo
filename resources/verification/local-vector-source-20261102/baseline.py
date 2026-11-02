from pathlib import Path
import hashlib,json,os,shutil,socket,sqlite3,subprocess,time,urllib.request,urllib.error,uuid
R=Path.cwd();E=Path(__file__).resolve().parent;S=E/'private/before-final';S.mkdir(parents=True,exist_ok=False)
a=json.loads((R/'resources/verification/store002-20261101/artifact.json').read_text(encoding='utf-8'));exe=R/a['path'];assert hashlib.sha256(exe.read_bytes()).hexdigest()==a['sha256']
data=S/'data';shutil.copytree(R/'packaging/sample-data',data)
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
token=uuid.uuid4().hex;env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))};env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_STATE_PATH=str(S/'state.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=uuid.uuid4().hex,GEOSERVER_RS_WATCH_DATA_DIR='false');base=f'http://127.0.0.1:{port}'
def call(path):
 req=urllib.request.Request(base+path,headers={'Authorization':'Bearer '+token})
 try:
  with urllib.request.urlopen(req,timeout=20) as r:return r.status,r.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
p=subprocess.Popen([str(exe)],env=env,stdout=(S/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 for _ in range(120):
  assert p.poll() is None
  try:
   if call('/health/ready')[0]==200:break
  except OSError:pass
  time.sleep(.25)
 else:raise RuntimeError('readiness')
 query='/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=ne:populated_places&OUTPUTFORMAT=application/json&COUNT=1'
 assert call(query)[0]==200
 with sqlite3.connect(data/'data/ne/natural_earth.gpkg') as db:db.execute('ALTER TABLE populated_places ADD COLUMN lifecycle_new TEXT');assert any(row[1]=='lifecycle_new' for row in db.execute('PRAGMA table_info(populated_places)'))
 status,body=call(query);obj=json.loads(body);assert status==200 and 'lifecycle_new' not in obj['features'][0]['properties']
 schema_status,schema=call('/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=DescribeFeatureType&TYPENAMES=ne:populated_places');assert schema_status==200 and b'lifecycle_new' not in schema
 prj=data/'data/sf/archsites.prj';prj.write_bytes(prj.read_bytes()+b'\n')
 shp_status,shp_body=call('/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=sf:archsites&OUTPUTFORMAT=application/json&COUNT=1');assert shp_status==200
 (E/'before-gpkg.bin').write_bytes(body);(E/'before-schema.bin').write_bytes(schema);(E/'before-shapefile.bin').write_bytes(shp_body)
 (E/'baseline.json').write_text(json.dumps({'nativeSha256':a['sha256'],'defectReproduced':True,'modifiedGpkgStillReturns200':True,'newSourceSchemaWithCachedSchema':True,'changedPrjStillReturns200':True,'operatingDataTouched':False},indent=2)+'\n',encoding='utf-8',newline='\n');print('Before fix: changed GeoPackage retains old public schema; source sidecar change accepted. Defect reproduced.',flush=True)
finally:
 p.terminate();p.wait(20);(E/'before-shutdown.json').write_text(json.dumps({'ownedNativeExited':p.poll() is not None})+'\n')
