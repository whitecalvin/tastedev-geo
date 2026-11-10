"""Own one temporary Unicode edit row/alias without touching retained originals."""
from pathlib import Path
import hashlib
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request
import uuid

E = Path(__file__).resolve().parent
R = Path.cwd()
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
action = sys.argv[1]
assert action in ('prepare', 'style', 'status', 'cleanup')
f = json.loads((E / 'private/unicode-key-fixture.json').read_text())
d = json.loads((E / 'private/environment.json').read_text())
a = json.loads((E / 'artifact.json').read_text())
n = json.loads((E / 'native-live.json').read_text())
auth = json.loads((E / 'private/native/auth.json').read_text())
assert a['sha256'] == n['nativeSha256'] == sha(R / a['path'])
assert all(sha(R / name) == digest for name, digest in a['source'].items())
env = {k: v for k, v in os.environ.items() if not k.startswith(('PG', 'POSTGIS'))}
env['PGCLIENTENCODING'] = 'UTF8'
psql = [str(R / 'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),
        '-X', '-At', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', str(d['port']),
        '-U', 'life_owner', '-d', 'tastegeo_composite_20261102']


def sql(query):
    return subprocess.check_output(psql, input=query.encode(), env=env).decode().strip()


assert Path(sql("SELECT current_setting('data_directory')")).resolve() == (E / 'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment') == d['marker']
assert re.fullmatch(r'unicode_key_[a-f0-9]{12}', f['schema'])
table = '"' + f['schema'] + '".unicode_keys'
path = E / 'unicode-admin-fixture.json'
if action == 'prepare':
    assert not path.exists(), 'Resume the existing owned fixture'
    key = uuid.uuid4().hex[:12]
    state = {'status': 'PREPARING', 'nativeSha256': a['sha256'],
             'store': 'unicode_ui_store_' + key, 'alias': 'unicode_ui_' + key,
             'region': '브라우저_' + key, 'sequence': 7110,
             'storeCreated': False, 'featureCreated': False,
             'requests': [], 'operatingDataTouched': False, 'wholeProductComplete': False}
else:
    state = json.loads(path.read_text(encoding='utf-8'))
    if state['nativeSha256'] != a['sha256']:
        if '--resume-shared-schemas' in sys.argv:
            boundary_file = 'shared-postgis-source-boundary.json'
            boundary = json.loads((E / boundary_file).read_text())
            middle = json.loads((E / ('artifact-' + boundary['fromNative'] + '.json')).read_text())
            assert sha(R / middle['path']) == middle['sha256']
            creator = json.loads((E / ('artifact-' + state['nativeSha256'] + '.json')).read_text())
            assert sha(R / creator['path']) == creator['sha256']
            lookup = json.loads((E / 'targeted-edit-source-boundary.json').read_text())
            assert {n for n, h in creator['source'].items() if middle['source'].get(n) != h} == {'crates/tastegeo-server/src/edit_operations.rs'}
            assert set(middle['source']) - set(creator['source']) == {'crates/tastegeo-server/src/edit_operations/tests/targeted_lookup.rs'}
            assert middle['source']['crates/tastegeo-server/src/edit_operations.rs'] == lookup['currentSourceSha256']
            assert lookup['normalizedReversalEqualsBefore']
            changed = {n for n, h in middle['source'].items() if a['source'].get(n) != h}
            assert changed == set(boundary['changed'])
            assert set(a['source']) - set(middle['source']) == set(boundary['added'])
            assert all(a['source'][n] == h['after'] and middle['source'][n] == h['before'] for n, h in boundary['changed'].items())
            assert all(a['source'][n] == h for n, h in boundary['added'].items())
            assert boundary['preservedWfsQualification']['allWfsProducerInputsUnchanged']
            pipeline = json.loads((E / 'shared-postgis-pipeline.json').read_text())
            assert pipeline['status'] == 'SOURCE_GATES_PASS_ORIGINAL_KEY_BROWSER_RETRY_PENDING'
            required = {'shared-postgis-fixture-clippy', 'shared-postgis-clippy', 'shared-postgis-store-debug',
                        'shared-postgis-store-release', 'identity-live-shared-postgis-debug',
                        'identity-live-shared-postgis-release', 'shared-postgis-server-debug',
                        'identity-live-shared-postgis-server-debug',
                        'identity-live-shared-postgis-server-release', 'release-build'}
            assert required <= {item['mode'] for item in pipeline['gates'] if item['exit'] == 0}
            for mode in required:
                gate = json.loads((E / (mode + '-gate.json')).read_text())
                assert gate['exit'] == 0 and not gate['changedDuringGate']
                correction = json.loads((E / 'shared-postgis-fixture-correction.json').read_text())
                assert not correction['productionInputsChanged']
                assert not correction['oldFullServerDebugExecutedCasesChanged']
                assert correction['integrationTestWasIgnoredInFullServerDebug']
                assert all(gate['inputs'].get(n) == h or (
                    mode in correction['reusedPriorGates']
                    and n == correction['path']
                    and gate['inputs'].get(n) == correction['beforeSha256']
                    and h == correction['afterSha256']
                ) for n, h in a['source'].items())
                assert sha(E / (mode + '.log')) == gate['logSha256']
        else:
            boundary_file = 'targeted-edit-source-boundary.json'
            assert '--resume-targeted-lookup' in sys.argv
            previous = json.loads((E / ('artifact-' + state['nativeSha256'] + '.json')).read_text())
            assert sha(R / previous['path']) == previous['sha256'] == state['nativeSha256']
            boundary = json.loads((E / 'targeted-edit-source-boundary.json').read_text())
            changed = {name for name, digest in previous['source'].items()
                       if a['source'].get(name) != digest}
            added = set(a['source']) - set(previous['source'])
            assert changed == {'crates/tastegeo-server/src/edit_operations.rs'}
            assert added == {'crates/tastegeo-server/src/edit_operations/tests/targeted_lookup.rs'}
            assert a['source']['crates/tastegeo-server/src/edit_operations.rs'] == boundary['currentSourceSha256']
            assert boundary['normalizedReversalEqualsBefore']
            assert boundary['preservedWfsQualification']['allWfsProducerInputsUnchanged']
        # Keep the creator candidate and exact row/key. Record the qualified
        # replacement instead of regenerating a fixture after a candidate change.
        candidates = state.setdefault('resumedCandidates', [])
        if a['sha256'] not in [item['nativeSha256'] for item in candidates]:
            candidates.append({'nativeSha256': a['sha256'],
                               'sourceBoundarySha256': sha(E / boundary_file),
                               'originalRowAndKeysRetained': True})
assert re.fullmatch(r'브라우저_[a-f0-9]{12}', state['region'])
predicate = f'"순번"=7110 AND "구역"=\'{state["region"]}\''
root = '/rest/workspaces/qa/datastores/'
store_path = root + state['store'] + '.json'
ft = root + state['store'] + '/featuretypes/' + state['alias'] + '.json'


def save():
    path.write_text(json.dumps(state, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')


def protected():
    value = sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM '
                + table + ' t WHERE NOT (' + predicate + ')')
    assert hashlib.sha256(value.encode()).hexdigest() == f['rowsSha256']
    value = sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.assets t')
    assert hashlib.sha256(value.encode()).hexdigest() == f['originalAssetsSha256']


def request(method, target, payload=None, media='application/json'):
    body = (None if payload is None else payload.encode() if isinstance(payload, str)
            else json.dumps(payload, ensure_ascii=False).encode())
    headers = {'Content-Type': media, 'Authorization': 'Bearer ' + auth['admin']}
    try:
        with urllib.request.urlopen(urllib.request.Request(n['baseUrl'] + target,
                data=body, headers=headers, method=method), timeout=45) as response:
            code, raw = response.status, response.read()
    except urllib.error.HTTPError as error:
        code, raw = error.code, error.read()
    state['requests'].append({'method': method, 'path': target, 'status': code,
                              'responseSha256': hashlib.sha256(raw).hexdigest()})
    save()
    protected()
    return code


protected()
if action == 'prepare':
    assert sql('SELECT count(*) FROM ' + table + ' WHERE ' + predicate) == '0'
    save()
    assert request('GET', store_path) == 404
    payload = {'dataStore': {'name': state['store'], 'type': 'PostGIS',
        'connectionParameters': {'secretReference': {'string': 'POSTGIS_URL'},
                                'schema': {'string': f['schema']}, 'exposePrimaryKeys': True}}}
    assert request('POST', root.rstrip('/') + '.json', payload) == 201
    state['storeCreated'] = True
    save()
    assert request('POST', root + state['store'] + '/featuretypes.json',
                   {'featureType': {'name': state['alias'], 'nativeName': 'unicode_keys',
                                    'srs': 'EPSG:4326'}}) == 201
    state['featureCreated'] = True
    save()
    sql('INSERT INTO ' + table + '("순번","구역",label,geom) VALUES '
        + f"(7110,'{state['region']}','browser-seed',ST_SetSRID(ST_Point(128,36),4326))")
    state['status'] = 'READY_FOR_ACTUAL_BROWSER'
    save()
elif action == 'style':
    assert state['featureCreated'] and not state.get('styleCreated')
    source = E / 'reference/data/styles/default_point.sld'
    assert source.is_file() and source.stat().st_size < 32768
    style = 'unicode_ui_point_' + state['alias'].removeprefix('unicode_ui_')
    state['style'] = style
    state['styleSource'] = {'path': source.relative_to(E).as_posix(), 'sha256': sha(source)}
    state['styleSetupReason'] = 'Owned Native bootstrap has no styles directory; explicitly configure the frozen reference point style for the UI fixture.'
    save()
    assert request('GET', '/rest/workspaces/qa/styles/' + style + '.sld') == 404
    assert request('POST', '/rest/workspaces/qa/styles?name=' + style,
                   source.read_text(encoding='utf-8'), 'application/vnd.ogc.sld+xml') == 201
    state['styleCreated'] = True
    save()
    assert request('PUT', '/rest/workspaces/qa/layers/' + state['alias'] + '.json',
                   {'layer': {'defaultStyle': {'name': 'qa:' + style}}}) == 200
    state['explicitPointStyleConfigured'] = True
    save()
elif action == 'cleanup':
    sql('DELETE FROM ' + table + ' WHERE ' + predicate)
    if state['featureCreated']:
        assert request('DELETE', '/rest/workspaces/qa/layers/' + state['alias'] + '.json') in (200, 404)
        assert request('DELETE', ft) in (200, 404)
    if state['storeCreated']:
        assert request('DELETE', store_path) in (200, 404)
    if state.get('styleCreated'):
        assert request('DELETE', '/rest/workspaces/qa/styles/' + state['style'] + '.sld') in (200, 404)
    assert request('GET', store_path) == 404
    state['status'] = 'CLEANED_ORIGINAL_ROWS_PRESERVED'
    save()
protected()
print(json.dumps({'status': state['status'], 'alias': state['alias'],
    'fid': state['alias'] + '.7110.' + state['region'],
    'probeLabels': json.loads(sql("SELECT COALESCE(json_agg(label),'[]')::text FROM " + table + ' WHERE ' + predicate)),
    'url': 'http://localhost:60427/admin/catalog/layers/view?workspace=qa&name=' + state['alias']}, ensure_ascii=False))
