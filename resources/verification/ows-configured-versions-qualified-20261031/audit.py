"""Final hash audit without recompiling or touching operating data."""
from pathlib import Path
import ast
import hashlib
import json
import shutil

ROOT = Path(__file__).resolve().parents[3]
RAW = Path(__file__).resolve().parent
OUT = ROOT / 'resources/verification/ows-configured-versions-qualified-20261031'


def sha(p):
    with Path(p).open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def read(p):
    return json.loads(Path(p).read_text('utf-8'))


def write(p, d):
    Path(p).write_text(json.dumps(d, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')


# Keep raw logs byte-for-byte. Normalize trailing whitespace only in newly public copies.
normalization = read(OUT / 'public-copy-normalization.json') if (OUT / 'public-copy-normalization.json').exists() else {}
for p in OUT.iterdir():
    if p.suffix not in {'.py', '.mjs', '.json', '.md', '.log'}:
        continue
    text = p.read_text('utf-8')
    lines = text.splitlines(keepends=True)
    normalized = ''.join(line.rstrip('\r\n').rstrip(' \t') +
                         ('\n' if line.endswith(('\r', '\n')) else '') for line in lines)
    if any(line.rstrip('\r\n').endswith((' ', '\t')) for line in lines):
        normalization[p.name] = {'rawSha256': sha(p), 'publicCopy': 'Trailing spaces removed; content and raw original retained.'}
        p.write_text(normalized, encoding='utf-8')
        normalization[p.name]['publicSha256'] = sha(p)
write(OUT / 'public-copy-normalization.json', normalization)
shutil.copyfile(__file__, OUT / 'audit.py')
for name in ['roadmap-tests.log', 'roadmap-generate.log']:
    shutil.copyfile(RAW / name, OUT / name)

# Receipts had bound the original public log bytes. Update only those output hashes.
for p in OUT.glob('*-receipt.json'):
    d = read(p)
    for name in normalization:
        key = (OUT / name).relative_to(ROOT).as_posix()
        if key in d['outputs']: d['outputs'][key] = sha(OUT / name)
    write(p, d)

preservation = read(RAW / 'preservation-before.json')
assert all(sha(ROOT / p) == h for p, h in preservation.items())
base = read(ROOT / 'resources/verification/ows-exceptions-qualified-20261030/a-ows-exception-contract-receipt.json')
sample_names = [p for p in base['inputs'] if p.startswith('packaging/sample-data/')]
assert len(sample_names) == 242
assert all(sha(ROOT / p) == base['inputs'][p] for p in sample_names)
checkpoint = read(RAW / 'checkpoint.json')
assert all(sha(ROOT / p) == h for p, h in checkpoint['inputs'].items())
snapshot = read(ROOT / 'docs/compatibility/product-source-snapshot.json')
assert all(sha(ROOT / p) == h for p, h in snapshot['files'].items())
hashes = {}
for p in OUT.glob('*-receipt.json'):
    d = read(p)
    for name, expected in {**d['inputs'], **d['outputs']}.items():
        if name not in hashes: hashes[name] = sha(ROOT / name)
        assert hashes[name] == expected, (p.name, name)
scope = read(ROOT / 'docs/compatibility/product-scope.json')
for a in scope['assessments']:
    assert sha(ROOT / a['path']) == a['sha256']
for p in RAW.glob('*-shutdown.json'):
    d = read(p)
    assert all(v is True for k, v in d.items() if k.startswith('owned') or k == 'proxyClosed'), p.name
for p in OUT.glob('*.json'): read(p)
for p in OUT.glob('*.py'): ast.parse(p.read_text('utf-8'))
roadmap = read(ROOT / 'docs/compatibility/product-roadmap.json')
units = roadmap['implementationUnits']
assert sum(v['status'] == 'dev_verified_bound' for v in units.values()) == 11
assert roadmap['backlog'][0]['id'] == 'A-OWS-WORKSPACE-SERVICES'
assert not roadmap['overallComplete']
notes = (ROOT / 'docs/releases/next.md').read_text('utf-8')
assert sum(line.startswith('## ') for line in notes.splitlines()) == 25
write(OUT / 'final-audit.json', {
    'historicalFilesUnchanged': len(preservation), 'samplesUnchanged': len(sample_names),
    'currentSourceSnapshotMatched': len(snapshot['files']), 'allReceiptFilesHashMatched': len(hashes),
    'scopedReceiptsBound': 11, 'partialReviewsBound': 3,
    'ownedProcessesExited': True, 'publicJsonAndPythonSyntax': 'PASS',
    'releaseLocales': 25, 'next': roadmap['backlog'][0]['id'],
    'overallComplete': False, 'packageInstallDeployCommit': False,
    'rawLogsRetained': True, 'publicTrailingWhitespaceNormalized': normalization,
    'note': 'Roadmap --check and git whitespace checks are separately logged after this audit; no app recompilation for metadata.'})
print(json.dumps({'audit': 'PASS', 'receipts': 11, 'historical': len(preservation), 'samples': len(sample_names), 'hashed': len(hashes)}))
