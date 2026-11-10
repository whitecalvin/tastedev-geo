from pathlib import Path
import hashlib, json, os, shutil, socket, subprocess, sys, time, urllib.request, uuid

R = Path.cwd()
E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
a = json.loads((E/'artifact.json').read_text())
assert sha(R/a['path']) == a['sha256']
d = json.loads((E/'private/environment.json').read_text())
state = E/'private/native'
data = state/'data'
workspace = data/'workspaces/qa'
if '--resume' in sys.argv:
    assert json.loads((E/'native-shutdown.json').read_text())['ownedNativeExited']
    auth = json.loads((state/'auth.json').read_text())
    port = auth['port']
    with socket.socket() as candidate: candidate.bind(('127.0.0.1',port))
    if (state/'stop').exists(): (state/'stop').unlink()
else:
    state.mkdir(exist_ok=False)
    workspace.mkdir(parents=True)
    source = R/'resources/verification/postgis-primary-current-20261102/private/native/data/workspaces/qa'
    for name in ['workspace.xml','namespace.xml']:
        shutil.copy2(source/name, workspace/name)
    (data/'security').mkdir()
    (data/'security/layers.properties').write_text('*.*.r=reader,administrator\n*.*.w=administrator\nmode=CHALLENGE\n',encoding='utf-8')
    (data/'wfs.xml').write_text('<wfs><enabled>true</enabled><serviceLevel>COMPLETE</serviceLevel></wfs>',encoding='utf-8')
    with socket.socket() as candidate:
        candidate.bind(('127.0.0.1',0))
        port = candidate.getsockname()[1]
    auth = {'admin':uuid.uuid4().hex,'reader':uuid.uuid4().hex,'port':port}
    (state/'auth.json').write_text(json.dumps(auth),encoding='utf-8')
base = f'http://127.0.0.1:{port}'
env = {k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','PG','POSTGIS'))}
env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),
           GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ONLINE_RESOURCE=base+'/ows',
           GEOSERVER_RS_ADMIN_BEARER_TOKEN=auth['admin'],GEOSERVER_RS_BEARER_TOKEN=auth['reader'],
           GEOSERVER_RS_WATCH_DATA_DIR='false',POSTGIS_URL=d['compositeUrl'],
           TASTEGEO_EDIT_RECOVERY_GENERATION=d['generation'],GEOSERVER_RS_LOCK_SCHEMA='edit_locks',GEOSERVER_RS_LOCK_PREFIX='qa',
           TEMP=str(E/'private/tmp'),TMP=str(E/'private/tmp'),TMPDIR=str(E/'private/tmp'))
child = subprocess.Popen([str(R/a['path'])],cwd=R,env=env,stdout=(state/'server.log').open('ab'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
    for _ in range(300):
        assert child.poll() is None,'Owned Native exited; inspect private/native/server.log'
        try:
            with urllib.request.urlopen(base+'/health/ready',timeout=2) as response:
                if response.status == 200: break
        except OSError: pass
        time.sleep(.2)
    else: raise RuntimeError('Owned Native readiness deadline')
    (E/'native-live.json').write_text(json.dumps({'baseUrl':base,'pid':child.pid,'nativeSha256':a['sha256'],'version':a['version'],'ownedOnly':True},indent=2)+'\n',encoding='utf-8',newline='\n')
    print('Owned isolated Native ready; credentials remain private.',flush=True)
    end = time.monotonic()+14400
    while time.monotonic()<end and not (state/'stop').exists():
        assert child.poll() is None,'Owned Native unexpectedly exited'
        time.sleep(1)
finally:
    child.terminate()
    try: child.wait(30)
    except subprocess.TimeoutExpired: child.kill(); child.wait()
    (E/'native-shutdown.json').write_text(json.dumps({'ownedNativeExited':child.poll() is not None,'operatingDataTouched':False,'stateRetained':True})+'\n',encoding='utf-8')
