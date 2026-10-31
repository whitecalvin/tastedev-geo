from pathlib import Path
import json,subprocess,os,time,urllib.request,base64
R=Path.cwd();E=Path(__file__).resolve().parent;state=E/'reference';old=json.loads((E/'reference-process.json').read_text());assert json.loads((E/'reference-live-shutdown.json').read_text())['ownedReferenceExited'];cmd=old['command'].copy();portfile=state/'port-r2';assert not portfile.exists();cmd[-1]=str(portfile);env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG'))};env.update(TEMP=str(state/'tmp'),TMP=str(state/'tmp'),TMPDIR=str(state/'tmp'));p=subprocess.Popen(cmd,cwd=old['cwd'],env=env,stdout=(state/'server-r2.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 auth='Basic '+base64.b64encode(b'admin:geoserver').decode()
 for _ in range(180):
  if p.poll() is not None:raise RuntimeError('Owned reference restart failed')
  try:
   base='http://127.0.0.1:'+portfile.read_text().strip()+'/geoserver';q=urllib.request.Request(base+'/rest/about/version.json',headers={'Authorization':auth})
   with urllib.request.urlopen(q,timeout=2) as v:assert b'3.1.0-SNAPSHOT' in v.read()
   break
  except (OSError,TimeoutError):time.sleep(.5)
 else:raise RuntimeError('Owned reference readiness timeout')
 (E/'reference-r2-live.json').write_text(json.dumps({'baseUrl':base,'pid':p.pid,'sameRuntimeAndData':True})+'\n');print('Owned reference resumed with unchanged runtime/data',flush=True)
 deadline=time.monotonic()+3600
 while time.monotonic()<deadline and not (state/'stop-r2').exists():
  if p.poll() is not None:raise RuntimeError('Owned reference unexpectedly exited')
  time.sleep(1)
finally:
 p.terminate();p.wait(30);(E/'reference-r2-shutdown.json').write_text(json.dumps({'ownedReferenceExited':True,'dataRetained':True})+'\n')
