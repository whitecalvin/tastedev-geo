"""Replay the 627 stored reference3 requests against a current Native build.

The frozen GeoServer 3.1.0-SNAPSHOT responses come from
reference3-v034-current-20261102/current-results.json; only Native is called again.
Normalization is copied from that run's measure-root.py so the verdicts stay comparable.
Usage: python rerun.py <tastegeo-server.exe>   (run from the repository root)
"""
from pathlib import Path
import hashlib, json, os, shutil, socket, subprocess, sys, time, urllib.error, urllib.request, uuid
import xml.etree.ElementTree as ET

R = Path.cwd()
E = Path(__file__).resolve().parent
OLD = E.parent / 'reference3-v034-current-20261102'
exe = Path(sys.argv[1]).resolve()
state = E / 'native-state'
if state.exists():
    shutil.rmtree(state)
shutil.copytree(R / 'packaging/sample-data', state / 'data')
token = uuid.uuid4().hex + uuid.uuid4().hex
with socket.socket() as s:
    s.bind(('127.0.0.1', 0))
    port = s.getsockname()[1]
env = {k: v for k, v in os.environ.items() if not k.startswith(('GEOSERVER', 'TASTEGEO', 'POSTGIS', 'PG'))}
env.update(GEOSERVER_DATA_DIR=str(state / 'data'), GEOSERVER_RS_STATE_PATH=str(state / 'runtime.json'),
           GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}', GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,
           GEOSERVER_RS_BEARER_TOKEN=uuid.uuid4().hex, GEOSERVER_RS_WATCH_DATA_DIR='false')
native = f'http://127.0.0.1:{port}'


def call(c):
    h = {'Authorization': 'Bearer ' + token}
    if c['mime']:
        h['Content-Type'] = c['mime']
    req = urllib.request.Request(native + c['path'], data=c['body'].encode() if c['body'] is not None else None,
                                 headers=h, method=c['method'])
    try:
        with urllib.request.urlopen(req, timeout=30) as v:
            return v.status, dict(v.headers), v.read()
    except urllib.error.HTTPError as e:
        return e.code, dict(e.headers), e.read()


def norm(status, h, b):
    d = {'status': status, 'mime': h.get('Content-Type', h.get('content-type', '')).lower().replace(' ', '')}
    try:
        n = ET.fromstring(b)
        d.update(root=n.tag, version=n.get('version'))
        d['errors'] = [{'code': x.get('exceptionCode', x.get('code')), 'locator': x.get('locator')}
                       for x in n.iter() if x.tag.split('}')[-1] in ['Exception', 'ServiceException']]
    except ET.ParseError:
        d['notXml'] = True
    return d


old = json.loads((OLD / 'current-results.json').read_text(encoding='utf-8'))
assert old['count'] == 627
p = subprocess.Popen([str(exe)], cwd=R, env=env, stdout=(E / 'server.log').open('wb'), stderr=subprocess.STDOUT,
                     creationflags=subprocess.CREATE_NO_WINDOW)
try:
    for _ in range(300):
        if p.poll() is not None:
            raise RuntimeError('Native exited')
        try:
            if urllib.request.urlopen(native + '/health/ready', timeout=1).status == 200:
                break
        except OSError:
            time.sleep(.1)
    else:
        raise RuntimeError('Native readiness timeout')
    cases = []
    for c in old['cases']:
        n = norm(*call(c['request']))
        cases.append({'case': c['case'], 'request': c['request'], 'equal': n == c['reference'],
                      'equalBefore': c['equal'], 'native': n, 'nativeBefore': c['native'], 'reference': c['reference']})
finally:
    p.terminate()
    p.wait(20)
    shutil.rmtree(state, ignore_errors=True)

changed = [c['case'] for c in cases if c['native'] != c['nativeBefore']]
result = {'count': len(cases), 'equal': sum(c['equal'] for c in cases), 'different': sum(not c['equal'] for c in cases),
          'nativeSha256': hashlib.sha256(exe.read_bytes()).hexdigest(), 'baselineNativeSha256': old['nativeSha256'],
          'nativeChanged': changed, 'nowEqual': [c['case'] for c in cases if c['equal'] and not c['equalBefore']],
          'nowDifferent': [c['case'] for c in cases if not c['equal'] and c['equalBefore']],
          'stillDifferent': [c['case'] for c in cases if not c['equal'] and not c['equalBefore']],
          'scope': old['scope'] + ' Reference responses reused from reference3-v034-current-20261102; only Native re-run.',
          'cases': cases}
(E / 'results.json').write_text(json.dumps(result, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')
print(json.dumps({k: v for k, v in result.items() if k != 'cases'}, ensure_ascii=False, indent=1))
