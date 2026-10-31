from pathlib import Path
import json,os,shutil,socket,subprocess,sys,time,urllib.request,uuid
R=Path.cwd();E=Path(__file__).resolve().parent;state=E/'workspace-native';resume='--resume' in sys.argv;state.mkdir(exist_ok=resume);data=state/'data';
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
 groups=[]
 for script,label,oracle in [('capture.py','workspace-current','reference-valid.json'),('defaults.py','defaults-current','reference-defaults-final.json'),('defaults-enabled-global.py','defaults-enabled-current','reference-defaults-enabled-global.json'),('links.py','links-current','reference-links.json')]:
  if not (resume and script!='links.py'):
   with (E/(label+('-resume' if resume else '')+'.log')).open('wb') as f:p=subprocess.run([sys.executable,'-B',str(E/('workspace-'+script)),base,label,'Bearer '+token],stdout=f,stderr=subprocess.STDOUT)
   assert p.returncode==0,label
  else:assert (E/(label+'.json')).is_file(),'missing prior successful group'
  expected=json.loads((E/('workspace-'+oracle)).read_text(encoding='utf-8'))['cases'];actual=json.loads((E/(label+'.json')).read_text(encoding='utf-8'))['cases']
  if script=='links.py':
   keys=['service','operation','pathSuffix','followStatus','followVersion'];expected=[{k:c[k] for k in keys} for c in expected];actual=[{k:c[k] for k in keys} for c in actual]
  else:expected=[c['result'] for c in expected];actual=[c['result'] for c in actual]
  comparisons=[{'index':i,'equal':x==y,'expected':x,'actual':y} for i,(x,y) in enumerate(zip(expected,actual,strict=True))];groups.append({'group':label,'cases':comparisons,'equal':sum(x['equal'] for x in comparisons),'different':sum(not x['equal'] for x in comparisons)})
  assert all(x['equal'] for x in comparisons),label
 (E/'workspace-comparison.json').write_text(json.dumps({'groups':groups,'equal':sum(g['equal'] for g in groups),'different':sum(g['different'] for g in groups),'nativeSha256':a['sha256'],'scope':'Same pinned workspace settings/version/fallback and follow-link oracle requests. No complete schema/rendering acceptance.'},indent=2)+'\n');print('Workspace contract groups PASS',flush=True)
finally:
 child.terminate()
 try:child.wait(20)
 except subprocess.TimeoutExpired:child.kill();child.wait()
 (E/'workspace-shutdown.json').write_text(json.dumps({'ownedNativeExited':child.poll() is not None,'fixturesRetained':True})+'\n')
