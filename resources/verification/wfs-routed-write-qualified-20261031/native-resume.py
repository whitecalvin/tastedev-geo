from pathlib import Path
import json,subprocess,os,time,sys,urllib.request,urllib.parse,socket,hashlib,shutil
R=Path.cwd();E=Path(__file__).resolve().parent;source=E/sys.argv[1];state=E/sys.argv[2];exe=Path(sys.argv[3]).resolve();assert source.resolve().is_relative_to(E.resolve());(source/'stop').touch()
shutdown=E/(source.name+'-shutdown.json')
for _ in range(100):
 if shutdown.exists():break
 time.sleep(.2)
else:raise RuntimeError('Original owned Native shutdown timeout')
assert json.loads(shutdown.read_text())['ownedNativeExited'];old=json.loads((E/(source.name+'-live.json')).read_text());auth=json.loads((source/'auth.json').read_text());pg=json.loads((E/'database.json').read_text());base=old['baseUrl'];port=urllib.parse.urlsplit(base).port
with socket.socket() as check:check.bind(('127.0.0.1',port))
state.mkdir(exist_ok=False);shutil.copyfile(source/'auth.json',state/'auth.json');env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))};env.update(GEOSERVER_DATA_DIR=str(source/'data'),GEOSERVER_RS_STATE_PATH=str(source/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=auth['admin'].removeprefix('Bearer '),GEOSERVER_RS_BEARER_TOKEN=auth['reader'].removeprefix('Bearer '),GEOSERVER_RS_WATCH_DATA_DIR='false',GEOSERVER_RS_ONLINE_RESOURCE=base+'/ows',POSTGIS_URL=f'postgresql://wfs_app@127.0.0.1:{pg["port"]}/postgres?sslmode=disable',POSTGIS_B_URL=f'postgresql://wfs_app@127.0.0.1:{pg["port"]}/routed_second?sslmode=disable',GEOSERVER_RS_LOCK_SCHEMA='native',GEOSERVER_RS_LOCK_PREFIX='policy')
if 'recovery' in sys.argv:env['TASTEGEO_EDIT_RECOVERY_GENERATION']=json.loads((E/'private/recovery-generation.json').read_text())['generation']
def launch():return subprocess.Popen([str(exe)],cwd=R,env=env,stdout=(state/('server-'+str(time.time_ns())+'.log')).open('wb'),stderr=subprocess.STDOUT,stdin=subprocess.DEVNULL,creationflags=subprocess.CREATE_NO_WINDOW)
p=launch()
try:
 for _ in range(120):
  if p.poll() is not None:raise RuntimeError('Owned resumed Native exited')
  try:
   if urllib.request.urlopen(base+'/health/ready',timeout=2).status==200:break
  except (OSError,TimeoutError):pass
  time.sleep(.2)
 else:raise RuntimeError('Owned resumed Native readiness timeout')
 (E/(state.name+'-live.json')).write_text(json.dumps({'baseUrl':base,'pid':p.pid,'exeSha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'preservedRuntimeState':source.name,'sameUrlAndCredentials':True})+'\n');print('Owned Native resumed '+state.name,flush=True);deadline=time.monotonic()+3600
 while time.monotonic()<deadline and not (state/'stop').exists():
  if p.poll() is not None:raise RuntimeError('Owned resumed Native unexpectedly exited')
  if (state/'restart').exists():
   (state/'restart').unlink();p.terminate();p.wait(20);p=launch();(state/'restarted.json').write_text(json.dumps({'pid':p.pid,'sameRuntimePath':True,'sameExeSha256':hashlib.sha256(exe.read_bytes()).hexdigest()})+'\n')
  time.sleep(.5)
finally:
 p.terminate();p.wait(20);(E/(state.name+'-shutdown.json')).write_text(json.dumps({'ownedNativeExited':True,'originalDataStateAndCredentialsRetained':True})+'\n')
