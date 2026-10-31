from pathlib import Path
import concurrent.futures,hashlib,json,os,shutil,socket,subprocess,sys,time,urllib.request,urllib.error,uuid,xml.etree.ElementTree as ET
ROOT=Path.cwd();R=Path(__file__).resolve().parent;exe=Path(sys.argv[1]).resolve();state=R/sys.argv[2];state.mkdir(exist_ok=False)
shutil.copytree(ROOT/'packaging/sample-data',state/'data')
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
token=str(uuid.uuid4());reader=str(uuid.uuid4())
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG'))}
env.update(GEOSERVER_DATA_DIR=str(state/'data'),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=reader,GEOSERVER_RS_WATCH_DATA_DIR='false',GEOSERVER_RS_ONLINE_RESOURCE=f'http://127.0.0.1:{port}/ows')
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
 start()
 result=subprocess.run([sys.executable,'-B',str(R/'capture.py'),base,'native-r4','Bearer '+token],cwd=ROOT,stdout=(R/'native-capture.log').open('wb'),stderr=subprocess.STDOUT)
 assert result.returncode==0
 expected=json.loads((R/'reference-valid.json').read_text())['cases'];actual=json.loads((R/'native-r4.json').read_text())['cases']
 compared=[{'case':e['case'],'reference':e['result'],'native':a['result'],'equal':e['result']==a['result']} for e,a in zip(expected,actual,strict=True)]
 (R/'differential-r4.json').write_text(json.dumps({'nativeSha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'cases':compared,'equal':sum(c['equal'] for c in compared),'different':sum(not c['equal'] for c in compared)},indent=2)+'\n')
 for script,label,reference in [('defaults.py','native-r4-defaults','reference-defaults-final.json'),('defaults-enabled-global.py','native-r4-defaults-enabled-global','reference-defaults-enabled-global.json')]:
  result=subprocess.run([sys.executable,'-B',str(R/script),base,label,'Bearer '+token],cwd=ROOT,stdout=subprocess.DEVNULL,stderr=subprocess.STDOUT);assert result.returncode==0
  expected_defaults=json.loads((R/reference).read_text())['cases'];actual_defaults=json.loads((R/(label+'.json')).read_text())['cases']
  diffs=[{'case':e['case'],'reference':e['result'],'native':a['result'],'equal':e['result']==a['result']} for e,a in zip(expected_defaults,actual_defaults,strict=True)]
  (R/(label+'-comparison.json')).write_text(json.dumps({'cases':diffs,'equal':sum(x['equal'] for x in diffs),'different':sum(not x['equal'] for x in diffs),'nativeSha256':hashlib.sha256(exe.read_bytes()).hexdigest()},indent=2)+'\n')
  assert all(d['equal'] for d in diffs),[d for d in diffs if not d['equal']]
 checks.append('independent-create-defaults42-not-global-inheritance')
 result=subprocess.run([sys.executable,'-B',str(R/'links.py'),base,'native-r4-links','Bearer '+token],cwd=ROOT,stdout=subprocess.DEVNULL,stderr=subprocess.STDOUT);assert result.returncode==0
 expected_links=json.loads((R/'reference-links.json').read_text())['cases'];actual_links=json.loads((R/'native-r4-links.json').read_text())['cases']
 keys=['service','operation','pathSuffix','followStatus','followVersion']
 assert [{k:c[k] for k in keys} for c in expected_links]==[{k:c[k] for k in keys} for c in actual_links]
 checks.append('advertised-links3-follow-same-workspace-policy')
 status,b=call('/rest/services/wfs/workspaces/ne/settings.json');obj=json.loads(b)['wfs'];assert status==200 and obj['serviceLevel']=='COMPLETE';checks.append('source-workspace-COMPLETE-imported')
 snapshot=hashlib.sha256((state/'runtime.json').read_bytes()).hexdigest()
 assert call('/rest/services/wms/workspaces/missing/settings.json','PUT',{'wms':{'name':'WMS','title':'DO NOT APPLY'}})[0]==404
 checks.append('unknown-configuration-target-never-writes-global')
 assert call('/rest/services/wms/workspaces/sf/settings.json','PUT',{'wms':{'title':'no'}},reader)[0]==403
 assert call('/rest/services/wms/workspaces/sf/settings.json','DELETE',auth=reader)[0]==403
 assert call('/rest/services/wms/workspaces/sf/settings.json','DELETE',auth=None)[0]==401
 assert snapshot==hashlib.sha256((state/'runtime.json').read_bytes()).hexdigest();checks.append('auth-reader-put-delete-no-state-change')
 assert call('/rest/services/wms/workspaces/sf/settings','PUT',b'<wms><disabledVersions><unexpected/></disabledVersions></wms>',mime='application/xml')[0]==400
 assert snapshot==hashlib.sha256((state/'runtime.json').read_bytes()).hexdigest();checks.append('malformed-local-XML-preserves-state')
 assert call('/rest/services/wms/settings.json','PUT',{'wms':{'disabledVersions':{'org.geotools.util.Version':[{'version':'1.3.0'}]}}})[0]==200
 assert settings('sf',['1.1.1'],'SF only')[0]==200
 assert settings('topp',['1.3.0'],'TOPP only')[0]==200
 def verify(i):
  workspace,version,title=('sf','1.3.0','SF only') if i%2 else ('topp','1.1.1','TOPP only')
  status,b=call(f'/{workspace}/wms?SERVICE=WMS&REQUEST=GetCapabilities&WORKSPACE=other')
  xml=ET.fromstring(b);assert status==200 and xml.get('version')==version
  titles=[e.text for e in xml.iter() if e.tag.split('}')[-1]=='Title'];assert title in titles
 with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:list(pool.map(verify,range(40)))
 checks.append('parallel40-request-local-overlay-and-query-scope-spoof-blocked')
 assert call('/sf/wms?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=topp:states&STYLES=&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=16&HEIGHT=16&FORMAT=image/png')[0]==404
 checks.append('foreign-workspace-data-rejected-before-execution')
 stop();start();verify(1);verify(0);checks.append('restart-preserves-overrides-and-global')
 assert call('/rest/services/wms/workspaces/sf/settings.json','DELETE')[0]==200
 assert call('/rest/services/wms/workspaces/sf/settings.json')[0]==404
 status,b=call('/sf/wms?SERVICE=WMS&REQUEST=GetCapabilities');assert status==200 and ET.fromstring(b).get('version')=='1.1.1';checks.append('delete-restores-global-after-restart')
 assert all(c['equal'] for c in compared),[c for c in compared if not c['equal']]

finally:
 stop()
 (R/'native-r4-extra.json').write_text(json.dumps({'checks':checks,'nativeSha256':hashlib.sha256(exe.read_bytes()).hexdigest()},indent=2)+'\n')
 (R/'native-r4-shutdown.json').write_text(json.dumps({'ownedNativeExited':child is None or child.poll() is not None,'stateRetained':True})+'\n')
