"""Preserve existing published reads across the scoped-backend assembly change.

This is Native-to-Native regression evidence, not a new GeoServer qualification.
Only the already-owned local Native and its retained composite-schema resources
are queried; no catalog, row, draft, key or recovery state is written.
"""
from pathlib import Path
import decimal
import hashlib
import json
import sys
import urllib.error
import urllib.parse
import urllib.request

R = Path.cwd()
E = Path(__file__).resolve().parent
mode = sys.argv[1]
assert mode in ('before', 'after')
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
live = json.loads((E / 'native-live.json').read_text())
assert live['ownedOnly']
base = urllib.parse.urlsplit(live['baseUrl'])
assert base.scheme == 'http' and base.hostname == '127.0.0.1' and base.port > 1024
manifest_path = E / 'artifact.json'
manifest = json.loads(manifest_path.read_text())
assert manifest['sha256'] == live['nativeSha256'] == sha(R / manifest['path'])
auth = json.loads((E / 'private/native/auth.json').read_text())
state = json.loads((E / 'private/native/runtime.json').read_text())['catalog']
resources = sorted(name for name, resource in state['resources'].items()
                   if state['stores'][resource['store']].get('native_schema') == 'composite')
assert resources and len(resources) <= 32
baseline_path = E / 'shared-postgis-read-baseline.json'
if mode == 'before' and baseline_path.exists():
    kept = json.loads(baseline_path.read_text())
    assert kept['nativeSha256'] == live['nativeSha256']
    assert all(sha(E / item['body']) == item['sha256'] for item in kept['records'])
    print('Unchanged retained read baseline reused; no requests repeated.')
    sys.exit(0)
old = None if mode == 'before' else json.loads(baseline_path.read_text())
if old:
    assert resources == old['resources']
    assert all(sha(R / n) == h for n, h in manifest['source'].items())
    assert all(sha(E / item['body']) == item['sha256'] for item in old['records'])
prefix = 'shared-postgis-reads-' + live['nativeSha256'][:8]
out = baseline_path if mode == 'before' else E / (prefix + '.json')
assert not out.exists()
records = []


def fetch(parameters, anonymous=False):
    headers = {} if anonymous else {'Authorization': 'Bearer ' + auth['reader']}
    request = urllib.request.Request(live['baseUrl'] + '/ows?' + urllib.parse.urlencode(parameters), headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=45) as response:
            status, body = response.status, response.read()
    except urllib.error.HTTPError as error:
        status, body = error.code, error.read()
    assert all(auth[key].encode() not in body for key in ['admin', 'reader'])
    name = prefix + '-' + str(len(records)) + '.bin'
    assert not (E / name).exists()
    (E / name).write_bytes(body)
    records.append({'request': parameters, 'anonymous': anonymous, 'status': status,
                    'body': name, 'sha256': hashlib.sha256(body).hexdigest()})
    assert status == (401 if anonymous else 200)
    return body


def features(body):
    document = json.loads(body, parse_float=decimal.Decimal)
    assert document['type'] == 'FeatureCollection'
    return sorted([{'id': f['id'], 'properties': f['properties'], 'geometry': f['geometry']}
                   for f in document['features']], key=lambda f: f['id'])


if old:
    for item in old['records']:
        body = fetch(item['request'], item['anonymous'])
        if not item['anonymous']:
            assert features(body) == features((E / item['body']).read_bytes()), item['request']
else:
    for version in ['1.0.0', '1.1.0', '2.0.0']:
        for name in resources:
            params = {'service': 'WFS', 'version': version, 'request': 'GetFeature',
                      'typeNames' if version == '2.0.0' else 'typeName': name,
                      'outputFormat': 'application/json'}
            found = features(fetch(params))
            if found:
                params = dict(params, featureID=found[0]['id'])
                assert features(fetch(params)) == found[:1]
        fetch(params, anonymous=True)
report = {'status': 'BASELINE_CAPTURED' if not old else 'EXISTING_NATIVE_READS_PRESERVED',
          'nativeSha256': live['nativeSha256'], 'resources': resources, 'records': records,
          'comparison': 'Exact parsed numeric values, IDs, properties and geometry; response timestamps excluded',
          'referenceNewRequests': 0, 'newGeoServerQualificationClaimed': False,
          'writesPerformed': 0, 'operatingDataTouched': False, 'wholeProductComplete': False}
if old:
    report['baselineSha256'] = sha(baseline_path)
out.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print(json.dumps({k: v for k, v in report.items() if k not in ['records', 'resources']}))
