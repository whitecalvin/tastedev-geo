from pathlib import Path
import base64,json,os,shutil,subprocess,time,urllib.request
E=Path(__file__).resolve().parent
state=E/'reference'
shutil.copyfile(E/'reference-live.json',E/'reference-first-live.json')
(state/'stop').touch()
for _ in range(120):
    if (E/'reference-live-shutdown.json').exists():break
    time.sleep(.25)
else:raise RuntimeError('Owned reference shutdown deadline')
assert json.loads((E/'reference-live-shutdown.json').read_text())['ownedReferenceExited']
original=json.loads((E/'reference-process.json').read_text());cmd=original['command'].copy()
port=state/'port-resume2';assert not port.exists();cmd[-1]=str(port)
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG'))}
env.update(TEMP=str(state/'tmp'),TMP=str(state/'tmp'),TMPDIR=str(state/'tmp'))
p=subprocess.Popen(cmd,cwd=original['cwd'],env=env,stdout=(state/'server-resume.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
    auth='Basic '+base64.b64encode(b'admin:geoserver').decode()
    for _ in range(180):
        if p.poll() is not None:raise RuntimeError('Owned reference failed')
        try:
            base='http://127.0.0.1:'+port.read_text().strip()+'/geoserver'
            req=urllib.request.Request(base+'/rest/about/version.json',headers={'Authorization':auth})
            with urllib.request.urlopen(req,timeout=2) as v:assert b'3.1.0-SNAPSHOT' in v.read()
            break
        except (OSError,TimeoutError):time.sleep(.5)
    else:raise RuntimeError('Owned reference readiness deadline')
    (E/'reference-live.json').write_text(json.dumps({'baseUrl':base,'pid':p.pid,'sameDataRuntimeAndDb':True,'source':'3.1.0-SNAPSHOT/43aad8a','runtimeRevision':'fbf8bbc9'})+'\n')
    print('Owned reference resumed; original data/runtime/DB retained',flush=True)
    deadline=time.monotonic()+3600
    while time.monotonic()<deadline and not (state/'stop-resume2').exists():
        if p.poll() is not None:raise RuntimeError('Owned reference exited unexpectedly')
        time.sleep(.5)
finally:
    p.terminate();p.wait(30)
    (E/'reference-resume2-shutdown.json').write_text(json.dumps({'ownedReferenceExited':True,'dataRuntimeAndDbRetained':True})+'\n')
