"""Run the existing Unicode probe only against Native; reuse actual frozen oracle.

No reference HTTP response is fabricated or sent. Original reference row/schema
responses are verified on disk and used explicitly as expected values. Only the
original marked temporary Native alias/store are registered and cleaned by the
unchanged probe, preserving rows and the original producer/evidence.
"""
from pathlib import Path
import hashlib
import json
import urllib.parse

E = Path(__file__).resolve().parent
producer = E / 'verify-unicode-key-http.py'
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
original = producer.read_text(encoding='utf-8')
assert original.count("for product in ['reference','native']:") == 1
frozen_path = E / 'unicode-key-http-0a5445d3.json'
frozen = json.loads(frozen_path.read_text())
assert frozen['status'] == 'SCOPED_READ_FID_SCHEMA_MATCH'
schemas = {}
sources = []
for item in frozen['requests']:
    if item['product'] != 'reference' or '/ows?' not in item['path']:
        continue
    query = urllib.parse.parse_qs(urllib.parse.urlsplit(item['path']).query)
    if query.get('REQUEST') != ['DescribeFeatureType']:
        continue
    assert item['status'] == 200 and sha(E / item['body']) == item['sha256']
    version = query['VERSION'][0]
    schemas[version] = (E / item['body']).read_bytes()
    sources.append({k: item[k] for k in ['path', 'status', 'body', 'sha256']})
assert set(schemas) == {'1.0.0', '1.1.0', '2.0.0'}
source = original.replace("for product in ['reference','native']:", "for product in ['native']:", 1)
assert source.count('\ntry:\n') == 1
source = source.replace('\ntry:\n', "\nstate['referenceSchema'] = {version: describe(raw) for version, raw in __frozen_schemas.items()}\nstate['referenceSchemaSources'] = __frozen_sources\nstate['referenceNewRequests'] = 0\nstate['nativeOnlyReplayProducer'] = __replay_binding\ntry:\n", 1)
scope = {'__file__': str(producer), '__frozen_schemas': schemas,
         '__frozen_sources': sources,
         '__replay_binding': {'producer': producer.name, 'producerSha256': sha(producer),
                              'frozenRecord': frozen_path.name, 'frozenRecordSha256': sha(frozen_path),
                              'runnerSha256': sha(Path(__file__)),
                              'effectiveSourceSha256': hashlib.sha256(source.encode()).hexdigest()}}
exec(compile(source, str(producer), 'exec'), scope)
