from pathlib import Path
import json,shutil,subprocess,os,socket,time,urllib.request,urllib.error,uuid,sys,hashlib
R=Path.cwd();E=Path(__file__).resolve().parent;state=E/sys.argv[1];state.mkdir(exist_ok=False);exe=Path(sys.argv[2]).resolve();pg=json.loads((E/'database.json').read_text());data=state/'data';
if len(sys.argv)>3 and sys.argv[3]=='samples':shutil.copytree(R/'packaging/sample-data',data)
else:data.mkdir()
source=E/'reference/data/workspaces/qa'
(data/'workspaces/qa').mkdir(parents=True,exist_ok=True)
for item in source.iterdir():
 if 'primary' in sys.argv and item.name in ['pg_b','pg_ro']:continue
 if item.is_dir():shutil.copytree(item,data/'workspaces/qa'/item.name)
 else:shutil.copy2(item,data/'workspaces/qa'/item.name)
for p in (data/'workspaces/qa').glob('*/datastore.xml'):
 s=p.read_text('utf-8').replace('key="schema">reference','key="schema">native')
 if p.parent.name=='pg_b':s=s.replace('</connectionParameters>','<entry key="secretReference">POSTGIS_B_URL</entry></connectionParameters>')
 p.write_text(s,encoding='utf-8')
(data/'wfs.xml').write_text('<wfs><enabled>true</enabled><title>Global policy</title><serviceLevel>COMPLETE</serviceLevel></wfs>')
with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
admin=str(uuid.uuid4());reader=str(uuid.uuid4());env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))}
env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=admin,GEOSERVER_RS_BEARER_TOKEN=reader,GEOSERVER_RS_WATCH_DATA_DIR='false',GEOSERVER_RS_ONLINE_RESOURCE=f'http://127.0.0.1:{port}/ows',POSTGIS_URL=f'postgresql://wfs_routed_0098_app@127.0.0.1:{pg["port"]}/tastegeo_routed_0098_20261101?sslmode=disable',GEOSERVER_RS_LOCK_SCHEMA='native',GEOSERVER_RS_LOCK_PREFIX='policy')
env['POSTGIS_B_URL']=f'postgresql://wfs_routed_0098_app@127.0.0.1:{pg["port"]}/tastegeo_routed_b_0098_20261101?sslmode=disable'
if 'recovery' in sys.argv:env['TASTEGEO_EDIT_RECOVERY_GENERATION']=json.loads((E/'private/recovery-generation.json').read_text())['generation']
child=subprocess.Popen([str(exe)],cwd=R,env=env,stdout=(state/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 base=f'http://127.0.0.1:{port}'
 for _ in range(120):
  if child.poll() is not None:raise RuntimeError('Owned Native exited; inspect state log')
  try:
   with urllib.request.urlopen(base+'/health/ready',timeout=2) as v:
    if v.status==200:break
  except (OSError,TimeoutError):pass
  time.sleep(.5)
 else:raise RuntimeError('Readiness timeout')
 (E/(state.name+'-live.json')).write_text(json.dumps({'baseUrl':base,'exeSha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'pid':child.pid},indent=2)+'\n')
 # Tokens remain in this ignored private fixture directory, never public evidence.
 (state/'auth.json').write_text(json.dumps({'admin':'Bearer '+admin,'reader':'Bearer '+reader}))
 print('Owned Native ready '+state.name,flush=True)
 deadline=time.monotonic()+3600
 while time.monotonic()<deadline and not (state/'stop').exists():
  if child.poll() is not None:raise RuntimeError('Owned Native unexpectedly exited')
  if (state/'restart').exists():
   (state/'restart').unlink();child.terminate();child.wait(20)
   child=subprocess.Popen([str(exe)],cwd=R,env=env,stdout=(state/('server-restart-'+str(time.time_ns())+'.log')).open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
   (state/'restarted.json').write_text(json.dumps({'pid':child.pid,'sameRuntimePath':True,'sameExeSha256':hashlib.sha256(exe.read_bytes()).hexdigest()})+'\n')
  time.sleep(1)
finally:
 child.terminate()
 try:child.wait(20)
 except subprocess.TimeoutExpired:child.kill();child.wait()
 (E/(state.name+'-shutdown.json')).write_text(json.dumps({'ownedNativeExited':child.poll() is not None})+'\n')
