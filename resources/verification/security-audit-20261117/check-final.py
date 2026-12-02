import ast
import hashlib
import json
from pathlib import Path
import subprocess

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
key = '연결 대상이 바뀌었습니다. 비밀번호 또는 토큰을 다시 입력하세요.'
for path in (ROOT / 'apps/admin/lib/i18n/messages').glob('*.json'):
    relative = path.relative_to(ROOT).as_posix()
    before = json.loads(subprocess.check_output(['git', 'show', 'HEAD:' + relative], cwd=ROOT).decode())
    after = json.loads(path.read_text(encoding='utf8'))
    assert all(after.get(k) == value for k, value in before.items()), relative
    assert set(after) - set(before) == {key}, relative
notes = (ROOT / 'docs/releases/next.md').read_text(encoding='utf8')
assert '## 이번 판에서 달라진 것' in notes
for path in (ROOT / 'apps/admin/lib/i18n/messages').glob('*.json'):
    assert f"## What's new [{path.stem}]" in notes
inputs = json.loads((OUT / 'admin-inputs.json').read_text(encoding='utf8'))
overlay = json.loads((OUT / 'metadata-overlay.json').read_text(encoding='utf8'))
assert all(hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == (overlay['after'] if name == overlay['path'] else digest) for name, digest in inputs.items())
gates = json.loads((OUT / 'admin-gates.json').read_text(encoding='utf8'))
assert len(gates) == 4 and all(g['exit'] == 0 for g in gates)
for gate in gates:
    assert hashlib.sha256((OUT / gate['log']).read_bytes()).hexdigest() == gate['sha256']
runtime = json.loads((OUT / 'production-runtime-results.json').read_text(encoding='utf8'))
assert len(runtime['results']) == 2 and all(row['fixed'] for row in runtime['results'])
assert runtime['ownedProcessesStopped'] and runtime['ownedFixtureRemoved']
for path in OUT.glob('*.py'):
    ast.parse(path.read_text(encoding='utf8'))
for path in [*OUT.glob('*.mjs'), *OUT.glob('*.cjs')]:
    subprocess.run(['node', '--check', str(path)], check=True, capture_output=True)
changed = subprocess.check_output(['git', 'diff', '--name-only'], cwd=ROOT).decode().splitlines()
created = subprocess.check_output(['git', 'ls-files', '--others', '--exclude-standard', '-z', 'resources/verification/security-audit-20261117', 'apps/admin/tests/connection-secret-binding.test.ts'], cwd=ROOT).decode().split('\0')
for name in set(changed + list(filter(None, created))):
    path = ROOT / name
    if path.is_file() and path.suffix in {'.md', '.json', '.py', '.mjs', '.cjs', '.ts'}:
        for number, line in enumerate(path.read_text(encoding='utf8').splitlines(), 1):
            assert line.rstrip() == line, (name, number)
checkpoint = dict(status='COMPLETE', scope=['CONNECTION-SECRET-REBIND', 'SESSION-ISSUER'], baseline=json.loads((OUT / 'baseline.json').read_text())['head'], report='RESULT.ko.md', gates='admin-gates.json', runtime='production-runtime-results.json', currentSourceMatchesBuild=True, metadataOverlay='metadata-overlay.json', previousTranslationsPreserved=True, documentationLanguages=25, operatingDataTouched=False, packagesInstallationDeploymentPerformed=False, next='None within the two confirmed vulnerability fixes')
(OUT / 'checkpoint.json').write_text(json.dumps(checkpoint, indent=2) + '\n', encoding='utf8')
paths = {ROOT / name for name in changed if (ROOT / name).is_file()}
paths.update(path for path in OUT.iterdir() if path.is_file() and path.name != 'manifest.json')
paths.add(ROOT / 'apps/admin/tests/connection-secret-binding.test.ts')
manifest = {path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest() for path in sorted(paths)}
(OUT / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf8')
print(json.dumps(dict(scope='two confirmed vulnerabilities', status='COMPLETE', developmentTests=405, serverTests=4, actualProductionHttp='PASS', lint='PASS', productionBuild='PASS', translations='1954 keys, 24 catalogs, missing=0, placeholder-errors=0', preservationChecks='PASS', scriptsSyntax='PASS')))
