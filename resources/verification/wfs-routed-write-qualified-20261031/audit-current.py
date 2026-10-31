"""Audit generated qualification metadata without repeating completed runtime gates."""
from pathlib import Path
import ast, collections, hashlib, json, subprocess, zipfile

R = Path.cwd()
Q = Path(__file__).resolve().parent

def read(p):
    return json.loads(p.read_text('utf-8'))

binding = read(Q/'candidate-binding.json')
snapshot = read(R/'docs/compatibility/product-source-snapshot.json')
roadmap = read(R/'docs/compatibility/product-roadmap.json')
assert snapshot['files'] == binding['inputs']
assert roadmap['candidate']['files'] == 1112
assert roadmap['candidate']['samples'] == 242
assert not roadmap['overallComplete'] and not roadmap['releaseEvidence']
units = roadmap['implementationUnits']
if isinstance(units, dict):
    units = [dict(v, id=k) for k,v in units.items()]
bound = [x for x in units if x['status'] == 'dev_verified_bound']
assert len(bound) == 15, [(x.get('id'),x['status']) for x in units]
assert any(x['id'] == 'A-WFS-ROUTED-WRITE-PROFILES' for x in bound)
pending = [x for x in roadmap['backlog'] if x.get('status') not in {'dev_verified_bound','reviewed_partial_bound'}]
assert pending[0]['id'] == 'A-OWS-EXCEPTION-PROFILES', pending[0]['id']
scope = read(R/'docs/compatibility/product-scope.json')
assert any(x['id']=='D-MULTI-BACKEND-EDIT-RECOVERY' and x['status']=='needs-analysis' for x in scope['findings'])
for a in scope['assessments']:
    assert 'A-WFS-ROUTED-WRITE-PROFILES' in a['findingIds']
    assert 'D-MULTI-BACKEND-EDIT-RECOVERY' in a['remainingFindings']
    assert hashlib.sha256((R/a['path']).read_bytes()).hexdigest() == a['sha256']
raw = read(Q/'raw-evidence-manifest.json')
archive = Q/'raw-evidence.zip'
assert hashlib.sha256(archive.read_bytes()).hexdigest() == raw['archiveSha256']
with zipfile.ZipFile(archive) as z:
    assert z.testzip() is None
    for name,h in raw['files'].items():
        assert hashlib.sha256(z.read(name)).hexdigest() == h, name
    assert not any('/private/' in n or n.endswith('/auth.json') for n in z.namelist())
for p in Q.iterdir():
    if p.suffix == '.json':
        read(p)
    if p.suffix == '.py':
        ast.parse(p.read_text('utf-8'), filename=p.name)
    if p.suffix in {'.json','.log','.py','.mjs','.md','.sql'}:
        s=p.read_text('utf-8')
        assert not any(v.rstrip(' \t') != v for v in s.splitlines()), p.name
        assert not s.endswith('\n\n'), p.name
notes=(R/'docs/releases/next.md').read_text('utf-8')
assert notes.count("## What's new [") == 24
result={'pass':True,'sourceInputs':1112,'samples':242,'boundScopedUnits':15,'next':pending[0]['id'],'overallComplete':False,'generatedReceiptHashVerification':'Reused the successful current product_roadmap.py generation, which hashes all receipt inputs/outputs; no duplicate full artifact hashing.', 'archiveFiles':len(raw['files']),'publicSyntaxAndWhitespace':True,'runtimeGatesRepeated':False,'reference':'Frozen3.1 core only','delivery':'No package/install/deploy/version/tag or release resume; commit/push separately user authorized.'}
(Q/'final-audit.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(json.dumps(result))
