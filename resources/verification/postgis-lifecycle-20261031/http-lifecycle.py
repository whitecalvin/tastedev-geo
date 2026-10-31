from pathlib import Path
import base64,hashlib,json,os,shutil,socket,subprocess,sys,time,urllib.request,urllib.error,urllib.parse,uuid,xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent;baseline='--baseline' in sys.argv;label=next((x.split('=',1)[1] for x in sys.argv if x.startswith('--run=')), 'baseline' if baseline else 'candidate');d=json.loads((E/'private/environment.json').read_text());exe=R/('artifacts/build/store-contract-20261031/tastegeo-server.exe' if baseline else json.loads((E/'artifact.json').read_text())['path']);state=E/'private'/label;data=state/'data';dst=data/'workspaces/qa';dst.mkdir(parents=True,exist_ok=False);src=E/'reference/data/workspaces/qa'
for n in ['workspace.xml','namespace.xml']:shutil.copy2(src/n,dst/n)
shutil.copytree(src/'life',dst/'life');(data/'wfs.xml').write_text('<wfs><enabled>true</enabled><serviceLevel>COMPLETE</serviceLevel></wfs>')
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
native=f'http://127.0.0.1:{port}';reference=json.loads((E/'reference-live.json').read_text())['baseUrl'];token=uuid.uuid4().hex;auths={'native':'Bearer '+token,'reference':'Basic '+base64.b64encode(b'admin:geoserver').decode()};env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))};env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=uuid.uuid4().hex,GEOSERVER_RS_WATCH_DATA_DIR='false',GEOSERVER_RS_ONLINE_RESOURCE=native+'/ows',POSTGIS_URL=d['url']+' application_name=life_native_'+label)
child=subprocess.Popen([str(exe)],cwd=R,env=env,stdout=(state/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW);P=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';dbup=True;cases=[]
def sql(text):return subprocess.check_output([str(P/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_lifecycle_20261031','-c',text],env=env,text=True).strip()
def control(operation):
 global dbup
 if operation=='stop':
  assert Path(sql("SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
 args=[str(P/'pg_ctl.exe'),'-D',d['data'],'-w']+(['-m','fast','stop'] if operation=='stop' else ['-l',str(E/'private/postgres.log'),'start'])
 with (E/(label+'-pg-'+operation+'.log')).open('wb') as f:subprocess.run(args,env=env,stdout=f,stderr=subprocess.STDOUT,check=True)
 dbup=operation=='start'
def request(product,operation,phase):
 base=native if product=='native' else reference;path='/wfs?'+urllib.parse.urlencode({'SERVICE':'WFS','VERSION':'2.0.0','REQUEST':operation,'TYPENAMES':'qa:points',**({'OUTPUTFORMAT':'application/json'} if operation=='GetFeature' else {})});start=time.monotonic();req=urllib.request.Request(base+path,headers={'Authorization':auths[product]})
 try:
  with urllib.request.urlopen(req,timeout=15) as r:status=r.status;b=r.read()
 except urllib.error.HTTPError as e:status=e.code;b=e.read()
 name=label+'-'+phase+'-'+product+'-'+operation;(E/(name+'.bin')).write_bytes(b);record={'phase':phase,'product':product,'operation':operation,'status':status,'ms':round((time.monotonic()-start)*1000),'sha256':hashlib.sha256(b).hexdigest(),'success':False}
 try:
  obj=json.loads(b);record.update(success=obj.get('type')=='FeatureCollection',features=[{k:f[k] for k in ['id','properties','geometry']} for f in obj.get('features',[])])
 except (ValueError,KeyError):
  node=ET.fromstring(b);record['success']=node.tag.endswith('schema');record['geometryTypes']=[x.get('type') for x in node.iter() if x.get('name')=='geom'];record['errorCodes']=[x.get('exceptionCode',x.get('code')) for x in node.iter() if x.tag.split('}')[-1] in ['Exception','ServiceException']]
 cases.append(record);return record
try:
 for _ in range(160):
  assert child.poll() is None,'Owned Native exited'
  try:
   if urllib.request.urlopen(native+'/health/ready',timeout=1).status==200:break
  except OSError:pass
  time.sleep(.1)
 else:raise RuntimeError('Native readiness deadline')
 before=sql("SELECT json_agg(t) FROM (SELECT id,name,ST_AsEWKB(geom)::text geom FROM sandbox.points ORDER BY id)t")
 for phase in ['before','down','restarted']:
  if phase=='down':control('stop')
  if phase=='restarted':control('start')
  for operation in ['GetFeature','DescribeFeatureType']:
   for product in ['native','reference']:
    r=request(product,operation,phase)
    if phase=='down' and operation=='GetFeature':assert not r['success'],r
    elif phase!='down' and (operation=='GetFeature' or not baseline):assert r['success'],r
 assert sql("SELECT json_agg(t) FROM (SELECT id,name,ST_AsEWKB(geom)::text geom FROM sandbox.points ORDER BY id)t")==before
 disconnects=[]
 if not baseline:
  for product in ['native','reference']:
   assert sql('SELECT marker FROM public.test_environment')==d['marker']
   holder=subprocess.Popen([str(P/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_lifecycle_20261031'],stdin=subprocess.PIPE,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,env=env|{'PGAPPNAME':'life_lock_controller'},text=True)
   raw=None
   try:
    holder.stdin.write('BEGIN; LOCK TABLE sandbox.points IN ACCESS EXCLUSIVE MODE;\n');holder.stdin.flush()
    for _ in range(50):
     if sql("SELECT count(*) FROM pg_locks l JOIN pg_stat_activity a USING(pid) WHERE a.application_name='life_lock_controller' AND l.mode='AccessExclusiveLock' AND l.granted")=='1':break
     time.sleep(.05)
    else:raise RuntimeError('owned table lock not acquired')
    u=urllib.parse.urlparse(native if product=='native' else reference);raw=socket.create_connection((u.hostname,u.port),timeout=3);path=u.path+'/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=qa:points&OUTPUTFORMAT=application/json';raw.sendall((f'GET {path} HTTP/1.1\r\nHost: {u.netloc}\r\nAuthorization: {auths[product]}\r\nConnection: close\r\n\r\n').encode())
    for _ in range(50):
     if sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND usename='life_app'")!='0':break
     time.sleep(.05)
    else:raise RuntimeError('HTTP query never reached owned DB lock')
    raw.close();raw=None;start=time.monotonic();cancelled=False
    for _ in range(30):
     if sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND usename='life_app'")=='0':cancelled=True;break
     time.sleep(.05)
    disconnects.append({'product':product,'cancelledBeforeLockRelease':cancelled,'ms':round((time.monotonic()-start)*1000)})
   finally:
    if raw:raw.close()
    holder.stdin.write('ROLLBACK;\n');holder.stdin.close();holder.wait(10)
   assert request(product,'GetFeature','after-disconnect')['success']
  (E/(label+'-disconnect-results.json')).write_text(json.dumps(disconnects,indent=2)+'\n')
 defect=[r for r in cases if r['product']=='native' and r['phase']=='restarted' and r['operation']=='DescribeFeatureType' and not r['success']]
 (E/(label+'-http-results.json')).write_text(json.dumps({'cases':cases,'count':len(cases),'disconnects':disconnects,'dataUnchanged':True,'oldMetadataDefectObserved':bool(defect),'nativeSha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'scope':'Actual WFS read and cached schema under an owned DB stop/restart. Backend error HTTP envelope differences retained.'},indent=2)+'\n');print(label,'actual HTTP lifecycle cases',len(cases),'old metadata defect',bool(defect),flush=True)
finally:
 if not dbup:control('start')
 child.terminate()
 try:child.wait(20)
 except subprocess.TimeoutExpired:child.kill();child.wait()
 (E/(label+'-shutdown.json')).write_text(json.dumps({'ownedNativeExited':child.poll() is not None,'ownedDatabaseRunningForNextGate':dbup,'operatingDataTouched':False})+'\n')
