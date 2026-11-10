"""Seal actual repaired insertion contracts before the next independent edit."""
from pathlib import Path
import hashlib
import json

E = Path(__file__).resolve().parent
R = Path.cwd()
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
a = json.loads((E / 'artifact.json').read_text())
n = json.loads((E / 'native-live.json').read_text())
assert sha(R / a['path']) == a['sha256'] == n['nativeSha256']
assert all(sha(R / name) == digest for name, digest in a['source'].items())
gates = {}
for mode in ['legacy-feature-id-clippy', 'legacy-feature-id-debug', 'legacy-feature-id-release', 'release-build']:
    record = E / (mode + '-gate.json')
    gate = json.loads(record.read_text())
    assert gate['exit'] == 0 and not gate['changedDuringGate']
    assert all(sha(R / name) == digest for name, digest in gate['inputs'].items())
    assert sha(E / (mode + '.log')) == gate['logSha256']
    if mode.endswith(('debug', 'release')):
        assert gate['passed'] == 146 and gate['ignored'] == 0
    gates[mode] = {'record': record.name, 'sha256': sha(record), 'passed': gate.get('passed')}
outputs = {}
requests = 0
for kind, count in [('plain', 8), ('dotted', 1)]:
    record = E / ('legacy-insert-replay-' + kind + '-' + a['sha256'][:8] + '.json')
    replay = json.loads(record.read_text(encoding='utf-8'))
    assert replay['status'] == 'SCOPED_VISIBLE_KEYS_CRUD_ROLLBACK_MATCH'
    assert replay['nativeSha256'] == a['sha256'] and replay['originalRowsPreserved']
    assert len([v for v in replay['cases'] if v['product'] == 'native']) == count
    reused = replay['reusedReference']
    assert sha(E / reused['record']) == reused['sha256']
    assert sha(E / reused['originalScript']) == reused['scriptSha256']
    assert reused['referenceHttpRequestsThisRun'] == 0
    for name, digest in reused['responseBindings'].items():
        assert sha(E / name) == digest
    for request in replay['requests']:
        assert request['product'] == 'native'
        if 'body' in request:
            assert sha(E / request['body']) == request['sha256']
        if request['method'] == 'POST' and request['path'] == '/ows':
            assert len(request['requestBodySha256']) == 64
    requests += len(replay['requests'])
    outputs[record.name] = sha(record)
target = E / 'LEGACY-INSERT-QUALIFICATION-20261106.json'
assert not target.exists()
target.write_text(json.dumps({'status': 'SCOPED_IMPLEMENTED_DEV_VERIFIED',
    'nativeSha256': a['sha256'], 'sourceMatchedAtQualification': True,
    'sourceBindings': {name: digest for name, digest in a['source'].items()
                       if name.startswith('crates/tastegeo-wfs/')},
    'gates': gates, 'outputs': outputs, 'nativeActualHttpRequests': requests,
    'writeConditions': 9, 'referenceNewHttpRequests': 0,
    'scope': 'Legacy fid insertion, full dotted type prefix, Unicode visible-key all-version update/delete and rollback',
    'remaining': ['Actual Unicode Admin save exposed a separate targeted recovery lookup capability defect; first feature and whole product remain open'],
    'originalRowsPreservedAfterEachReplay': True, 'operatingDataTouched': False,
    'wholeProductComplete': False}, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
before = E / 'before-targeted-edit-lookup'
before.mkdir(exist_ok=False)
(before / 'edit_operations.rs').write_bytes((R / 'crates/tastegeo-server/src/edit_operations.rs').read_bytes())
(before / 'artifact.json').write_bytes((E / 'artifact.json').read_bytes())
print('WFS insertion scope qualified; actual repaired writes9, fixed reference reused, Admin dependency remains open.')
