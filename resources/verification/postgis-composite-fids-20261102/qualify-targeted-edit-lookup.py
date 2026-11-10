"""Bind the implemented read-only broker fix and preserve the next write guard gap."""
from pathlib import Path
import hashlib
import json

R = Path.cwd()
E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
a = json.loads((E / 'artifact.json').read_text())
n = json.loads((E / 'native-live.json').read_text())
assert a['sha256'] == n['nativeSha256'] == sha(R / a['path'])
assert all(sha(R / name) == digest for name, digest in a['source'].items())
gates = {}
for mode in ['targeted-edit-clippy', 'targeted-edit-debug', 'targeted-edit-release', 'release-build']:
    p = E / (mode + '-gate.json')
    g = json.loads(p.read_text())
    assert g['exit'] == 0 and not g['changedDuringGate']
    assert all(sha(R / name) == digest for name, digest in g['inputs'].items())
    assert sha(E / (mode + '.log')) == g['logSha256']
    gates[mode] = {'record': p.name, 'sha256': sha(p), 'passed': g.get('passed'), 'ignored': g.get('ignored')}
assert gates['targeted-edit-debug']['passed'] == 317
assert gates['targeted-edit-release']['passed'] == 5
prefix = a['sha256'][:8]
generation_path = E / ('browser-unicode-' + prefix + '-generation.json')
generation = json.loads(generation_path.read_text())['data']['result']
assert generation['status'] == 200
own_path = E / ('browser-unicode-' + prefix + '-own-result.json')
own = json.loads(own_path.read_text())['data']['result']['inspections']
assert len(own) == 1 and own[0]['status'] == 200
assert json.loads(own[0]['responseBody'])['state'] == 'unconfirmed'
write_path = E / ('browser-unicode-' + prefix + '-a-save.json')
writes = json.loads(write_path.read_text())['writes']
assert len(writes) == 1 and writes[0]['status'] == 400
assert 'EDIT_TARGET' in writes[0]['responseBody']
path = E / 'TARGETED-EDIT-LOOKUP-QUALIFICATION-20261106.json'
assert not path.exists()
path.write_text(json.dumps({'status': 'SCOPED_READ_ONLY_LOOKUP_DEV_VERIFIED_WRITE_WORKFLOW_OPEN',
    'nativeSha256': a['sha256'], 'sourceMatchedAtQualification': True,
    'gates': gates,
    'actualRecords': {p.name: sha(p) for p in [generation_path, own_path, write_path]},
    'scope': 'Explicit-target generation and own result lookup in a routed multi-store environment',
    'actualWriteCompleted': False,
    'nextGap': 'Same-secret PostGIS stores in different schemas are assembled as distinct atomic backends; keep EDIT_TARGET safety guard and construct one scoped physical backend instead',
    'preserveOperationKey': json.loads(writes[0]['requestBody'])['operationKey'],
    'wholeProductComplete': False, 'operatingDataTouched': False}, indent=2) + '\n')
before = E / 'before-shared-postgis-schemas'
before.mkdir(exist_ok=False)
for source in ['crates/tastegeo-server/src/lib.rs', 'crates/tastegeo-store-postgis/src/lib.rs']:
    (before / ('server-lib.rs' if '/tastegeo-server/' in source else 'postgis-lib.rs')).write_bytes((R / source).read_bytes())
(before / 'artifact.json').write_bytes((E / 'artifact.json').read_bytes())
print('Targeted read-only broker lookup qualified; original unconfirmed key preserved and write coordinator gap remains open.')
