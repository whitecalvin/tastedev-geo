from pathlib import Path
import base64,hashlib,json,os,subprocess,time,urllib.request
R=Path.cwd();E=Path(__file__).resolve().parent;S=E/'reference';read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert read(E/'reference-live-shutdown.json')['ownedReferenceExited']
b=read(E/'input-audit.json');B=R/'resources/verification/reference3-runtime-20261030'
for n,h in b['libraries'].items():assert sha(B/'runtime'/n)==h,n
for n,h in b['launcherInputs'].items():assert sha(Path(n))==h,n
assert sha(B/'launcher/ReferenceServer.class')==b['launcherClassSha256']
cmd=read(E/'reference-process.json')['command'];assert Path(cmd[0]).resolve()==Path('C:/Users/whitecalvin/.jdks/jdk-21.0.2/bin/java.exe').resolve();assert cmd[-4]=='ReferenceServer';assert Path(cmd[-3]).resolve()==(B/'runtime').resolve();assert Path(cmd[-2]).resolve()==(S/'work').resolve();assert Path(cmd[-1]).resolve()==(S/'port').resolve()
if (S/'port').exists():(S/'port').rename(S/'port-before-current')
env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))};env.update(TEMP=str(S/'tmp'),TMP=str(S/'tmp'),TMPDIR=str(S/'tmp'))
p=subprocess.Popen(cmd,cwd=S,env=env,stdout=(S/'server-current.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 for _ in range(180):
  assert p.poll() is None
  try:
   base='http://127.0.0.1:'+(S/'port').read_text().strip()+'/geoserver';req=urllib.request.Request(base+'/rest/about/version.json',headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode()})
   with urllib.request.urlopen(req,timeout=2) as r:
    if r.status==200 and b'3.1.0-SNAPSHOT' in r.read():break
  except OSError:pass
  time.sleep(.5)
 else:raise RuntimeError('reference resume deadline')
 (E/'reference-current-live.json').write_text(json.dumps({'baseUrl':base,'samePinnedRuntime':True,'ownedPid':p.pid})+'\n');(E/'reference-live.json').write_text(json.dumps({'baseUrl':base,'samePinnedRuntime':True})+'\n');print('Owned fixed reference resumed for current candidate comparison',flush=True)
 deadline=time.monotonic()+3600
 while not (S/'current-stop').exists() and time.monotonic()<deadline:assert p.poll() is None;time.sleep(.25)
finally:
 p.terminate()
 try:p.wait(30)
 except subprocess.TimeoutExpired:p.kill();p.wait()
 (E/'reference-current-shutdown.json').write_text(json.dumps({'ownedReferenceExited':p.poll() is not None})+'\n')
