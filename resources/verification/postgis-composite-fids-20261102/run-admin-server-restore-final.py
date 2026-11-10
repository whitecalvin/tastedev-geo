"""Resume the owned refresh Admin from its persisted startup configuration.

No process memory/environment inspection. Original accounts, session signing,
server versions, drafts, audit and operation keys remain in their original files.
"""
from pathlib import Path
import hashlib, json, os, socket, subprocess, time, urllib.request

R = Path.cwd()
E = Path(__file__).resolve().parent
state = E/'private/admin-refresh'
assert json.loads((E/'admin-server-restore-shutdown.json').read_text())['ownedAdminExited']
build = json.loads((E/'admin-server-restore-final-build.json').read_text())
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
assert all(gate['exit'] == 0 for gate in build['gates'])
assert all(sha(R/name) == digest for name, digest in build['inputs'].items())
root = R/build['standalone']
assert (root/'server.cjs').is_file()
configuration = json.loads((state/'runtime-env.json').read_text())
assert configuration['HOSTNAME'] == '127.0.0.1'
assert configuration['TASTEGEO_BASE_URL'] == json.loads((E/'native-live.json').read_text())['baseUrl']
with socket.socket() as probe:
    probe.bind(('127.0.0.1',int(configuration['PORT'])))
node = R/'resources/verification/node-security-20261029/node.exe'
assert sha(node) == '1c331340fa6cac5e4294725959070a143fa0507195a78ad77eed7943f719aac9'
env = {key:value for key,value in os.environ.items() if not key.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG','NEXT_'))}
env.update(configuration)
stop = state/'stop'
if stop.exists():
    stop.unlink()
child = subprocess.Popen([str(node),str(root/'server.cjs')],cwd=root,env=env,stdin=subprocess.DEVNULL,stdout=(state/'server-restore-server.log').open('ab'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
base = 'http://127.0.0.1:'+configuration['PORT']
try:
    for _ in range(200):
        assert child.poll() is None, 'Owned Admin exited; inspect private visibility log'
        try:
            with urllib.request.urlopen(base+'/login',timeout=2) as response:
                if response.status == 200:
                    break
        except OSError:
            pass
        time.sleep(.2)
    else:
        raise RuntimeError('Owned Admin readiness deadline')
    (E/'admin-server-restore-final-live.json').write_text(json.dumps({'baseUrl':base,'pid':child.pid,'buildId':build['buildId'],'ownedOnly':True,'resumedOriginalRefreshState':True,'startupConfigurationSha256':sha(state/'runtime-env.json')},indent=2)+'\n',encoding='utf-8',newline='\n')
    print('Owned visibility Admin ready; persisted fixture accounts and operation state retained.',flush=True)
    deadline = time.monotonic()+14400
    while time.monotonic() < deadline and not stop.exists():
        assert child.poll() is None, 'Owned Admin unexpectedly exited'
        time.sleep(1)
finally:
    child.terminate()
    try:
        child.wait(30)
    except subprocess.TimeoutExpired:
        child.kill()
        child.wait()
    (E/'admin-server-restore-final-shutdown.json').write_text(json.dumps({'ownedAdminExited':child.poll() is not None,'stateRetained':True,'operatingDataTouched':False})+'\n',encoding='utf-8',newline='\n')
