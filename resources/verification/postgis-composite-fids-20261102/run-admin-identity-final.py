"""Resume the owned refresh Admin from its persisted startup configuration.

No process memory/environment inspection. Original accounts, session signing,
server versions, drafts, audit and operation keys remain in their original files.
"""
from pathlib import Path
import hashlib, json, os, socket, subprocess, time, urllib.request

R = Path.cwd()
E = Path(__file__).resolve().parent
state = E/'private/admin-refresh'
assert json.loads((E/'admin-refresh-shutdown.json').read_text())['ownedAdminExited']
build = json.loads((E/'admin-identity-final-build.json').read_text())
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
assert all(gate['exit'] == 0 for gate in build['gates'])
changed = [name for name, digest in build['inputs'].items() if not (R/name).is_file() or sha(R/name) != digest]
allowed_branding = {
    'app/apple-icon.png', 'app/favicon.ico', 'app/icon.png',
    'public/brand/logo-horizontal-reverse.png', 'public/brand/logo-horizontal.png',
    'public/brand/mark-128-reverse.png', 'public/brand/mark-128.png',
    'public/brand/mark-64-reverse.png', 'public/brand/mark-64.png',
    'public/icons/icon-192.png', 'public/icons/icon-512.png', 'public/icons/maskable-512.png',
}
assert all(name.removeprefix('apps/admin/') in allowed_branding for name in changed), changed
if changed:
    # Functional source is identical; preserve concurrent branding and use the
    # historical build only for functional checks, never current visual QA.
    app = R/'artifacts/build/postgis-composite-admin-identity-final-20261103/app'
    for name, digest in build['inputs'].items():
        copied = app/Path(name).relative_to('apps/admin')
        if name == 'apps/admin/next-env.d.ts':
            # Next emits this one generated type-reference path in the copy.
            expected = (R/name).read_text(encoding='utf-8').replace(
                './.runtime/response-resource-bounds-20261030/types/routes.d.ts',
                './.runtime/postgis-composite-identity-final-20261103/types/routes.d.ts')
            assert copied.read_text(encoding='utf-8') == expected
        elif name == 'apps/admin/tsconfig.json':
            original = json.loads((R/name).read_text(encoding='utf-8'))
            original['include'] += [
                '.runtime/postgis-composite-identity-final-20261103/types/**/*.ts',
                '.runtime/postgis-composite-identity-final-20261103/dev/types/**/*.ts',
            ]
            assert json.loads(copied.read_text(encoding='utf-8')) == original
        else:
            assert sha(copied) == digest, name
    assert all((R/name).is_file() and sha(R/name) == digest for name, digest in build['outputs'].items())
    (E/'admin-functional-reuse-20261105.json').write_text(json.dumps({
        'buildId': build['buildId'], 'changedBrandingOnly': changed,
        'originalBuildInputsAndOutputsVerified': True,
        'scope': 'Unchanged functional code; current branding visual qualification excluded',
    }, indent=2)+'\n', encoding='utf-8')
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
child = subprocess.Popen([str(node),str(root/'server.cjs')],cwd=root,env=env,stdin=subprocess.DEVNULL,stdout=(state/'identity-final-server.log').open('ab'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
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
    (E/'admin-identity-final-live.json').write_text(json.dumps({'baseUrl':base,'pid':child.pid,'buildId':build['buildId'],'ownedOnly':True,'resumedOriginalRefreshState':True,'startupConfigurationSha256':sha(state/'runtime-env.json')},indent=2)+'\n',encoding='utf-8',newline='\n')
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
    (E/'admin-identity-final-shutdown.json').write_text(json.dumps({'ownedAdminExited':child.poll() is not None,'stateRetained':True,'operatingDataTouched':False})+'\n',encoding='utf-8',newline='\n')
