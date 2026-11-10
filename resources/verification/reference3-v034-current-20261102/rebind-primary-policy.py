from pathlib import Path
import hashlib, json

R = Path.cwd()
E = Path(__file__).resolve().parent
P = R/'resources/verification/postgis-primary-current-20261102'
read = lambda p: json.loads(p.read_text(encoding='utf-8-sig'))
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
rel = lambda p: p.relative_to(R).as_posix()
def save(p, data):
    p.write_text(json.dumps(data, ensure_ascii=False, indent=2)+'\n', encoding='utf-8', newline='\n')

old = P/'a-postgis-primary-key-discovery-receipt.json'
d = read(old)
proof = read(E/'progress-policy-proof.json')
before = read(E/'progress-policy-before.json')
assert proof['status'] == 'PASS' and proof['passed'] == 30
assert proof['qualificationFunctionAstUnchanged'] == before['qualificationFunctionAst']
assert d['inputs']['tools/product_roadmap.py'] == before['toolBeforeSha256']
assert d['inputs']['tools/test_product_roadmap.py'] == before['testBeforeSha256']
for n, h in d['inputs'].items():
    if n not in proof['inputs']:
        assert sha(R/n) == h, n
for n, h in d['outputs'].items():
    assert sha(R/n) == h, n
for n, h in proof['inputs'].items():
    assert sha(R/n) == h, n
d['inputs'].update(proof['inputs'])
for name in ['progress-policy-before.json', 'progress-policy-proof.json', 'progress-tests.log']:
    d['outputs'][rel(E/name)] = sha(E/name)
d['outputs'][rel(old)] = sha(old)
for gate in d['gates']:
    if gate['name'] == 'roadmap-tests':
        gate.update(exit=0, evidence=rel(E/'progress-policy-proof.json'), passed=30)
d['reportingPolicyRebind'] = {
    'historicalReceipt': rel(old), 'sha256': sha(old),
    'unchangedQualificationFunctions': proof['qualificationFunctionAstUnchanged'],
    'scope': 'Only progress-reporting and test inputs changed. All original backend inputs/outputs remain byte-identical. Backend tests and actual PostGIS/GeoServer query results reused; not rerun. Historical receipt and its 26-test report are preserved.'}
target = E/'a-postgis-primary-key-discovery-policy-receipt.json'
save(target, d)
scope = read(R/'docs/compatibility/product-scope.json')
finding = next(f for f in scope['findings'] if f['id'] == d['findingId'])
assert finding['verificationProfile'] == 'server-only'
finding['receipt'] = rel(target)
save(R/'docs/compatibility/product-scope.json', scope)
print(json.dumps({'finding': d['findingId'], 'backendEvidenceReused': True,
                  'historicalReceiptUnchanged': sha(old), 'roadmapTests': 30}), flush=True)
