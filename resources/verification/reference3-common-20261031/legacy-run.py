from pathlib import Path
import json,os,shutil,socket,subprocess,sys,time,urllib.request,uuid
R=Path.cwd();E=Path(__file__).resolve().parent;state=E/'legacy-native';resume='--resume' in sys.argv;state.mkdir(exist_ok=resume);data=state/'data';
if not resume:shutil.copytree(R/'packaging/sample-data',data)
a=json.loads((E/'artifact-reuse.json').read_text());token=uuid.uuid4().hex;reader=uuid.uuid4().hex
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
base=f'http://127.0.0.1:{port}';env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG'))};env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=reader,GEOSERVER_RS_WATCH_DATA_DIR='false',GEOSERVER_RS_ONLINE_RESOURCE=base+'/ows')
child=subprocess.Popen([str(R/a['path'])],env=env,cwd=R,stdout=(state/('server-resume.log' if resume else 'server.log')).open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 for _ in range(120):
  assert child.poll() is None,'Owned workspace Native exited'
  try:
   if urllib.request.urlopen(base+'/health/ready',timeout=1).status==200:break
  except OSError:pass
  time.sleep(.1)
 else:raise RuntimeError('workspace Native readiness deadline')
 (E/'native-root').mkdir()
 (E/'native-root/auth.json').write_text(json.dumps({'admin':'Bearer '+token}))
 (E/'native-root-live.json').write_text(json.dumps({'baseUrl':base,'exeSha256':a['sha256']}))
 with (E/'legacy-default-settings.log').open('wb') as f:p=subprocess.run([sys.executable,'-B',str(E/'legacy-default-settings-root.py')],stdout=f,stderr=subprocess.STDOUT)
 assert p.returncode==0,'legacy default settings'
 print('Legacy default XML6 PASS',flush=True)

finally:
 child.terminate()
 try:child.wait(20)
 except subprocess.TimeoutExpired:child.kill();child.wait()
 (E/'legacy-shutdown.json').write_text(json.dumps({'ownedNativeExited':child.poll() is not None,'fixturesRetained':True})+'\n')
