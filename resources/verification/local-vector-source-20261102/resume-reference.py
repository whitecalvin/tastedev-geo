from pathlib import Path
import base64,hashlib,json,os,subprocess,time,urllib.request
R=Path.cwd();E=Path(__file__).resolve().parent;S=E/'reference';B=R/'resources/verification/reference3-runtime-20261030'
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert read(E/'reference-live-shutdown.json')['ownedReferenceExited']
assert read(E/'after-shutdown.json')['ownedNativeExited']
assert not (E/'after-progress.json').exists(),'No behavioral group may be repeated by this preflight-only resume'
for source,target in [(E/'private/after',E/'private/after-ownership-preflight'),(E/'after-bodies',E/'ownership-preflight-bodies')]:
 assert source.resolve().is_relative_to(E.resolve()) and target.resolve().is_relative_to(E.resolve()) and not target.exists();source.rename(target)
(E/'after-shutdown.json').rename(E/'after-ownership-shutdown.json')
audit=read(E/'input-audit.json')
for n,h in audit['libraries'].items():assert sha(B/'runtime'/n)==h,n
for n,h in audit['launcherInputs'].items():assert sha(Path(n))==h,n
assert sha(B/'launcher/ReferenceServer.class')==audit['launcherClassSha256']
cmd=read(E/'reference-process.json')['command'];assert cmd[-4]=='ReferenceServer' and Path(cmd[-2]).resolve()==(S/'work').resolve() and Path(cmd[-1]).resolve()==(S/'port').resolve()
assert (S/'stop').exists();(S/'stop').rename(S/'stop-before-preflight-resume')
(S/'port').rename(S/'port-before-preflight-resume')
env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))};env.update(TEMP=str(S/'tmp'),TMP=str(S/'tmp'),TMPDIR=str(S/'tmp'))
p=subprocess.Popen(cmd,cwd=S,env=env,stdout=(S/'server-resume.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 for _ in range(180):
  assert p.poll() is None
  try:
   base='http://127.0.0.1:'+(S/'port').read_text().strip()+'/geoserver';req=urllib.request.Request(base+'/rest/about/version.json',headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode()})
   with urllib.request.urlopen(req,timeout=2) as r:
    if r.status==200 and b'3.1.0-SNAPSHOT' in r.read():break
  except OSError:pass
  time.sleep(.5)
 else:raise RuntimeError('readiness deadline')
 (E/'reference-live.json').write_text(json.dumps({'baseUrl':base,'ownedPid':p.pid,'samePinnedRuntime':True})+'\n')
 (E/'ownership-preflight-resume.json').write_text(json.dumps({'cause':'psutil7/Windows returned TCP status NONE for the verified owned listening address. No behavioral source lifecycle test executed before this preflight stop.','proof':'listener-diagnostic.json','ownerImagePidAddressPortStillEnforced':True,'priorFixturesAndBodiesPreserved':True,'applicationRebuilt':False},indent=2)+'\n')
 print('Fixed reference resumed; owned PID/image/address/port check preserved.',flush=True)
 deadline=time.monotonic()+3600
 while not (S/'stop').exists() and time.monotonic()<deadline:assert p.poll() is None;time.sleep(.25)
finally:
 p.terminate();p.wait(30);(E/'reference-live-shutdown.json').write_text(json.dumps({'ownedReferenceExited':p.poll() is not None,'ownedPid':p.pid})+'\n')
