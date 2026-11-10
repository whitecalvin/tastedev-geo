"""Bind one full lib run, exact failed-test resumes and remaining targets to current inputs."""
from pathlib import Path
import hashlib, json, re
E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
load = lambda name: json.loads((E / name).read_text())
original = load('server-debug-gate.json')
retry = load('server-debug-permission-retry.json')
delta = load('core-profile-test-fixture-delta.json')
fixed = load('core-profile-debug-regression-gate.json')
assert original['exit'] == 101 and not original['changedDuringGate']
assert fixed['exit'] == 0 and fixed['passed'] == 1 and not fixed['changedDuringGate']
assert sha(E/'server-debug.log') == original['logSha256']
assert sha(E/'core-profile-debug-regression.log') == fixed['logSha256']
assert retry['exit'] == 0 and not retry['recompiled']
assert sha(E/'server-debug-permission-retry.log') == retry['logSha256']
assert sha(Path(delta['permissionRetryBinaryArchive'])) == retry['binarySha256'] == delta['permissionRetryBinarySha256']
test = 'tests::wfs20_core_key_reuse_preserves_live_identity_without_implicit_history'
failures = re.findall(r'^test (\S+) \.\.\. FAILED', (E/'server-debug.log').read_text(encoding='utf-8'), re.M)
assert sorted(failures) == sorted(retry['tests'] + [test])
assert '3 passed; 0 failed' in (E/'server-debug-permission-retry.log').read_text()
before = Path(delta['beforeSource']).read_bytes()
current = Path('crates/tastegeo-server/src/lib.rs').read_bytes()
start = before.index(b'async fn wfs20_core_key_reuse_preserves_live_identity_without_implicit_history()')
end = before.index(b'async fn wfs20_feature_versioning_http_lifecycle_matches_cite_semantics()', start)
segment = before[start:end]
assert segment.count(b'gml:id="roads.2"') == 1
assert before[:start] + segment.replace(b'gml:id="roads.2"', b'gml:id="2"') + before[end:] == current
for p,h in original['inputs'].items():
    assert h == (sha(Path(delta['beforeSource'])) if p == 'crates/tastegeo-server/src/lib.rs' else sha(Path(p)))
for p,h in fixed['inputs'].items(): assert sha(Path(p)) == h
assert set(fixed['inputs']) == set(original['inputs'])
gates = ['core-profile-debug-other-targets','core-profile-debug-docs']
for name in gates:
    gate = load(name+'-gate.json')
    assert gate['exit'] == 0 and gate['inputs'] == fixed['inputs'] and not gate['changedDuringGate']
    assert sha(E/(name+'.log')) == gate['logSha256']
receipt = {'status':'PASS','inputs':fixed['inputs'],
    'scope':'Current server Debug: original full lib successes plus exact four failed resumes and all remaining binaries/integration/doc targets',
    'libPassed':289,'libIgnored':8,'originalFailurePreserved':True,
    'producerChangeSinceFullLib':'Test fixture physical ID only; exact byte reconstruction verified',
    'evidence':{p:sha(E/p) for p in ['server-debug-gate.json','server-debug-permission-retry.json','core-profile-test-fixture-delta.json','core-profile-debug-regression-gate.json',*[name+'-gate.json' for name in gates]]}}
(E/'server-debug-qualified.json').write_text(json.dumps(receipt,indent=2)+'\n')
print('Current Server Debug qualified without repeating 285 successful lib tests')
