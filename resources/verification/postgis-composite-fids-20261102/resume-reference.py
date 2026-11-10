"""Resume the terminated owned fixed reference; keep its data and credentials."""
from pathlib import Path
import base64, hashlib, json, os, subprocess, time, urllib.request
R=Path.cwd();E=Path(__file__).resolve().parent;state=E/'reference';base=R/'resources/verification/reference3-runtime-20261030'
assert json.loads((E/'reference-live-shutdown.json').read_text())['ownedReferenceExited']
binding=json.loads((E/'reference-binding.json').read_text())
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
for name,digest in binding['libraries'].items():assert sha(base/'runtime'/name)==digest
for name,digest in binding['launcherInputs'].items():assert sha(Path(name))==digest
assert sha(base/'launcher/ReferenceServer.class')==binding['launcherClassSha256']
old=json.loads((E/'reference-process.json').read_text());old_live=json.loads((E/'reference-live.json').read_text())
assert Path(old['cwd']).resolve()==state.resolve() and old_live['privateFixture']
command=old['command'];assert command[-3:]==[str(base/'runtime'),str(state/'work'),str(state/'port')]
assert '-DGEOSERVER_DATA_DIR='+str(state/'data') in command
assert (state/'data/workspaces/qa').is_dir() and (E/'private/reference-auth.json').is_file()
for path in [E/'reference-process.json',E/'reference-live.json',E/'reference-live-shutdown.json']:
 archive=path.with_name(path.stem+'-before-resume-'+str(old['pid'])+path.suffix);assert not archive.exists();archive.write_bytes(path.read_bytes())
if (state/'stop').exists():(state/'stop').unlink()
environment={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG'))}
environment.update(TEMP=str(state/'tmp'),TMP=str(state/'tmp'),TMPDIR=str(state/'tmp'))
child=subprocess.Popen(command,cwd=state,env=environment,stdin=subprocess.DEVNULL,stdout=(state/'resume.log').open('ab'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
auth='Basic '+base64.b64encode(b'admin:geoserver').decode()
try:
 for _ in range(200):
  assert child.poll() is None,'Owned reference exited; inspect private resume log'
  try:
   url='http://127.0.0.1:'+(state/'port').read_text().strip()+'/geoserver'
   with urllib.request.urlopen(urllib.request.Request(url+'/rest/about/version.json',headers={'Authorization':auth}),timeout=2) as response:
    if response.status==200 and b'3.1.0-SNAPSHOT' in response.read():break
  except OSError:pass
  time.sleep(.5)
 else:raise RuntimeError('Owned reference readiness deadline')
 (E/'reference-process.json').write_text(json.dumps({'pid':child.pid,'command':command,'cwd':str(state)})+'\n',encoding='utf-8',newline='\n')
 (E/'reference-live.json').write_text(json.dumps({**old_live,'pid':child.pid,'baseUrl':url,'resumedExistingData':True})+'\n',encoding='utf-8',newline='\n')
 print('Fixed reference resumed from unchanged owned data and pinned runtime; credentials retained.',flush=True)
 deadline=time.monotonic()+14400
 while time.monotonic()<deadline and not (state/'stop').exists():
  assert child.poll() is None,'Owned reference unexpectedly exited'
  time.sleep(1)
finally:
 child.terminate()
 try:child.wait(30)
 except subprocess.TimeoutExpired:child.kill();child.wait()
 (E/'reference-live-shutdown.json').write_text(json.dumps({'ownedReferenceExited':child.poll() is not None,'stateRetained':True})+'\n',encoding='utf-8',newline='\n')
