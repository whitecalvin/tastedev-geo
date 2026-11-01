from pathlib import Path
import json,shutil,subprocess,os,socket,time,urllib.request,uuid,sys,hashlib
R=Path.cwd();E=Path(__file__).resolve().parent;state=E/sys.argv[1];state.mkdir(exist_ok=False);exe=Path(sys.argv[2]).resolve();data=state/'data';data.mkdir()
for source,target in [(E/'reference/data/workspaces/rasterqa',data/'workspaces/rasterqa'),(E/'reference/data/coverages/store003',data/'coverages/store003')]:shutil.copytree(source,target)
with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
admin=str(uuid.uuid4());reader=str(uuid.uuid4());env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))}
env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=admin,GEOSERVER_RS_BEARER_TOKEN=reader,GEOSERVER_RS_WATCH_DATA_DIR='false',GEOSERVER_RS_ONLINE_RESOURCE=f'http://127.0.0.1:{port}/ows')
child=subprocess.Popen([str(exe)],cwd=R,env=env,stdout=(state/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 base=f'http://127.0.0.1:{port}'
 for _ in range(120):
  assert child.poll() is None,'Owned Native stopped; inspect state log'
  try:
   with urllib.request.urlopen(base+'/health/ready',timeout=2) as v:
    if v.status==200:break
  except OSError:pass
  time.sleep(.5)
 else:raise RuntimeError('Native readiness timeout')
 (E/(state.name+'-live.json')).write_text(json.dumps({'baseUrl':base,'exeSha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'pid':child.pid},indent=2)+'\n');(state/'auth.json').write_text(json.dumps({'admin':'Bearer '+admin,'reader':'Bearer '+reader}))
 print('Owned Native ready '+state.name,flush=True)
 deadline=time.monotonic()+5400
 while time.monotonic()<deadline and not (state/'stop').exists():
  assert child.poll() is None;time.sleep(.5)
finally:
 child.terminate()
 try:child.wait(20)
 except subprocess.TimeoutExpired:child.kill();child.wait()
 (E/(state.name+'-shutdown.json')).write_text(json.dumps({'ownedNativeExited':child.poll() is not None})+'\n')
