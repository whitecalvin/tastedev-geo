from pathlib import Path
import concurrent.futures,hashlib,json,os,shutil,socket,subprocess,sys,time,urllib.request,urllib.error,uuid,xml.etree.ElementTree as ET
ROOT=Path.cwd();R=Path(__file__).resolve().parent;exe=Path(sys.argv[1]).resolve();state=R/sys.argv[2];state.mkdir(exist_ok=False)
shutil.copytree(ROOT/'packaging/sample-data',state/'data')
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
token=str(uuid.uuid4());reader=str(uuid.uuid4())
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG'))}
env.update(GEOSERVER_DATA_DIR=str(state/'data'),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=reader,GEOSERVER_RS_WATCH_DATA_DIR='false')
base=f'http://127.0.0.1:{port}';child=None
def start():
 global child
 child=subprocess.Popen([str(exe)],cwd=ROOT,env=env,stdin=subprocess.DEVNULL,stdout=(state/('server-'+str(time.time_ns())+'.log')).open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
 for _ in range(120):
  if child.poll() is not None:raise RuntimeError('Native exited before ready; inspect own log')
  try:
   if call('/health/ready')[0]==200:return
  except OSError:pass
  time.sleep(.5)
 raise RuntimeError('Native readiness timeout')
def stop():
 if child is None:return
 child.terminate()
 try:child.wait(20)
 except subprocess.TimeoutExpired:child.kill();child.wait()
def call(path,method='GET',body=None,auth=token,mime='application/json'):
 h={'Content-Type':mime}
 if auth:h['Authorization']='Bearer '+auth
 req=urllib.request.Request(base+path,data=json.dumps(body).encode() if isinstance(body,dict) else body,method=method,headers=h)
 try:
  with urllib.request.urlopen(req,timeout=30) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
def settings(workspace,disabled,title):
 return call(f'/rest/services/wms/workspaces/{workspace}/settings.json','PUT',{'wms':{'name':'WMS','enabled':True,'title':title,'disabledVersions':{'org.geotools.util.Version':[{'version':v} for v in disabled]}}})

checks=[]
try:
 for service in ['wms','wfs','wcs']:shutil.copyfile(R/('source-default-'+service+'.xml'),state/('data/workspaces/sf/'+service+'.xml'))
 start()
 expected=json.loads((R/'reference-source-defaults.json').read_text())['cases']
 for item in expected:
  service=item['service'];status,b=call('/rest/services/'+service+'/workspaces/sf/settings.json');assert status==200
  obj=json.loads(b)[service];actual={'service':service,'enabled':obj.get('enabled'),'title':obj.get('title'),'level':obj.get('serviceLevel'),'maxFeatures':obj.get('maxFeatures')};assert actual==item,(item,actual);checks.append(actual)
finally:
 stop()
 (R/'source-default-native.json').write_text(json.dumps({'cases':checks,'nativeSha256':hashlib.sha256(exe.read_bytes()).hexdigest()},indent=2)+'\n')
 (R/'source-default-native-shutdown.json').write_text(json.dumps({'ownedNativeExited':child is None or child.poll() is not None,'stateRetained':True})+'\n')
