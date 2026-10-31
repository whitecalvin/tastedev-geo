from pathlib import Path
import json,os,subprocess,socket,time,hashlib,urllib.request
R=Path.cwd();E=Path(__file__).resolve().parent;state=E/'native-root';a=json.loads((E/'final-artifact.json').read_text());exe=R/a['path'];pg=json.loads((E/'database.json').read_text());auth=json.loads((state/'auth.json').read_text());env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG'))}
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
env.update(GEOSERVER_DATA_DIR=str(state/'data'),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=auth['admin'].split(' ',1)[1],GEOSERVER_RS_BEARER_TOKEN=auth['reader'].split(' ',1)[1],GEOSERVER_RS_WATCH_DATA_DIR='false',GEOSERVER_RS_ONLINE_RESOURCE=f'http://127.0.0.1:{port}/ows',POSTGIS_URL=f'postgresql://wfs_app@127.0.0.1:{pg["port"]}/postgres?sslmode=disable',POSTGIS_B_URL=f'postgresql://wfs_app@127.0.0.1:{pg["port"]}/routed_second?sslmode=disable',GEOSERVER_RS_LOCK_SCHEMA='native',GEOSERVER_RS_LOCK_PREFIX='policy')
p=subprocess.Popen([str(exe)],cwd=R,env=env,stdout=(state/'server-resume.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 base=f'http://127.0.0.1:{port}'
 for _ in range(200):
  assert p.poll() is None
  try:
   if urllib.request.urlopen(base+'/health/ready',timeout=1).status==200:break
  except (OSError,TimeoutError):pass
  time.sleep(.2)
 else:raise RuntimeError('Resume readiness')
 (E/'native-root-live.json').write_text(json.dumps({'baseUrl':base,'exeSha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'pid':p.pid,'sameStateDataDbCredentials':True,'previous':'native-root-first-live.json'})+'\n');(E/'native-root-resume-ready.json').write_text('{"ready":true}\n');print('Same root candidate/state resumed',flush=True)
 deadline=time.monotonic()+1800
 while time.monotonic()<deadline and not (state/'stop-resume').exists():assert p.poll() is None;time.sleep(.5)
finally:
 p.terminate();p.wait(20);(E/'native-root-resume-shutdown.json').write_text('{"ownedNativeExited":true,"stateRetained":true}\n')
