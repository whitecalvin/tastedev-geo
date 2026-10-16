"""Read-only runtime evidence assembly; never starts apps or changes a database."""
from pathlib import Path
import base64
import datetime
import hashlib
import json
import re
import shutil
import subprocess

REPO = Path(__file__).resolve().parents[3]
GUIDE = Path(__file__).resolve().parent
HISTORY = REPO / 'resources/verification/restore-consistency-20261017'
RAW = REPO / 'resources/verification/restore-consistency-20261017-exact'


def digest(path):
    value = hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b''):
            value.update(block)
    return value.hexdigest()


def read(path):
    return json.loads(path.read_text(encoding='utf-8-sig'))


def save(name, value):
    (GUIDE / name).write_text(json.dumps(value, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')


assert read(RAW / 'shutdown.json')['pass']
all_cases = read(RAW / 'browser-results.json')
cases = [case for case in all_cases if case['name'] != 'minimum-role and control permissions']
assert len(cases) == 17 and all(case['pass'] for case in cases)
assert {case['nativeSha256'] for case in cases} == {digest(RAW / 'payload/tastegeo-server.exe')}
assert {case['adminBuildId'] for case in cases} == {'AAuZewU8N5ouOaYkn_AvI'}
assert read(RAW / 'final-database.json')['activeLocks'] == '0'

gates = []
logs = []
for path in sorted(list(HISTORY.glob('*.json')) + list(RAW.glob('*.json'))):
    value = read(path)
    if isinstance(value, dict) and all(key in value for key in ['name', 'args', 'exit', 'sha256']):
        log = path.parent / (value['name'] + '.log')
        assert digest(log) == value['sha256'], str(log)
        gates.append({**value, 'base': str(path.parent)})
        logs.append({'base': str(path.parent), 'path': log.name, 'sha256': digest(log), 'base64': base64.b64encode(log.read_bytes()).decode('ascii')})
        for item in value.get('snapshots', []):
            assert digest(Path(item['target'])) == item['sha256']
save('gates.json', gates)
save('gate-records.json', logs)
for gate in gates:
    if gate['name'] in ['postgis-debug-exact', 'postgis-release-exact', 'postgis-clippy-exact', 'native-build-exact', 'admin-build-uncertain-result', 'business-exact', 'stable-theme-exact']:
        assert gate['exit'] == 0, gate['name']

for name in ['browser-results.json', 'processes.json', 'processes-first.json', 'external-manifest.json', 'ui-export.json', 'final-database.json', 'database-outcomes.json', 'stable-theme-details.json', 'shutdown.json', 'shutdown-before-readback.json', 'shutdown-after-readback.json']:
    if not (RAW / name).exists():
        continue
    shutil.copyfile(RAW / name, GUIDE / name)
for name in ['initial-admin-artifact-limit.json', 'shutdown-before-visual.json', 'shutdown-after-probe.json']:
    shutil.copyfile(HISTORY / name, GUIDE / name)
shutil.copyfile(HISTORY / 'browser-results.json', GUIDE / 'historical-browser-results.json')
shutil.copyfile(HISTORY / 'geometry-measure-probe.log', GUIDE / 'geometry-measure-probe.log')
save('browser-results-final.json', cases)
for path in RAW.glob('consistency*.png'):
    shutil.copyfile(path, GUIDE / path.name)

evidence = []
for path in sorted(list(HISTORY.iterdir()) + list(RAW.iterdir())):
    if path.is_file() and path.suffix in ['.json', '.jsonl', '.log', '.sql', '.png', '.mjs', '.rs']:
        evidence.append({'base': str(path.parent), 'path': path.name, 'bytes': path.stat().st_size, 'sha256': digest(path)})
save('evidence-manifest.json', evidence)

artifacts = []
for base in [HISTORY / 'payload', RAW / 'payload', HISTORY / 'guide-before-row-encoding', HISTORY / 'admin-incomplete-before-error-message', REPO / 'apps/admin/.runtime/restore-consistency-20261017-final/standalone', REPO / 'apps/admin/.runtime/restore-consistency-20261017-final2/standalone']:
    assert base.is_dir(), str(base)
    for path in sorted(base.rglob('*')):
        if path.is_file():
            artifacts.append({'base': str(base), 'path': str(path.relative_to(base)), 'bytes': path.stat().st_size, 'sha256': digest(path)})
save('artifact-manifest.json', artifacts)
assert digest(RAW / 'payload/tastegeo-server.exe') == cases[0]['nativeSha256']
assert (REPO / 'apps/admin/.runtime/restore-consistency-20261017-final2/standalone/.runtime/restore-consistency-20261017-final2/BUILD_ID').read_text().strip() == cases[0]['adminBuildId']

sources = []
names = set()
for args in [['git', 'ls-files', '-z'], ['git', 'ls-files', '--others', '--exclude-standard', '-z']]:
    names.update(subprocess.check_output(args, cwd=REPO).decode('utf-8').split('\0'))
for name in sorted(names):
    path = REPO / name
    if not name or name.startswith(('resources/guides/', 'resources/verification/', '.qualification', 'geoserver/')):
        continue
    if path.is_file() and path.suffix.lower() in ['.rs', '.toml', '.lock', '.json', '.ts', '.tsx', '.mjs', '.cjs', '.js', '.css', '.png', '.svg', '.ico', '.sql', '.xml', '.xsd', '.ttf', '.woff2']:
        sources.append({'path': name, 'sha256': digest(path)})
save('source-inputs.json', sources)
harness = [{'path': path.name, 'sha256': digest(path)} for path in sorted(GUIDE.iterdir()) if path.suffix in ['.py', '.mjs', '.ps1', '.sql']]
save('harness-inputs.json', harness)

# Existing prior evidence is checked independently of source files intentionally changed now.
old = REPO / 'resources/guides/recovery-maintenance-20261016'
for item in read(GUIDE / 'prior-guide-inputs.json'):
    assert digest(REPO / item['path']) == item['sha256']
for item in read(old / 'artifact-manifest.json'):
    assert digest(Path(item['base']) / item['path']) == item['sha256']
for item in read(old / 'evidence-manifest.json'):
    assert digest(REPO / 'resources/verification/recovery-maintenance-20261016' / item['path']) == item['sha256']

# Identify preserved initial data in the actual consistent SQL backup, without restarting PG.
backup = (RAW / 'consistent.sql').read_text(encoding='utf-8')
rows = re.search(r'COPY qa_publish.points .*? FROM stdin;\n(.*?)\n\\\.', backup, re.S).group(1).splitlines()
assert len(rows) == 2 and rows[0].split('\t')[:2] == ['1', 'preserved']
save('backup-preservation.json', {'pass': True, 'backupSha256': digest(RAW / 'consistent.sql'), 'sourceSnapshotRows': 2, 'preservedFirstRow': rows[0], 'scope': 'Backup snapshot evidence; deliberately changed restore fixtures are separate. No post-shutdown live-source query claimed.'})

checkpoint = read(GUIDE / 'checkpoint.json')
checkpoint.update(status='DEV_VERIFIED_RESTORE_CONSISTENCY', nativeSha256=cases[0]['nativeSha256'], currentBuildCases=17, rowEncoding='postgres-record-text-v2', manifestVersion=2, shutdown=read(RAW / 'shutdown-after-readback.json'), next='User review or explicit commit/push; independent QA, installation and release remain separate.', at=datetime.datetime.now(datetime.timezone.utc).isoformat(), manifests={'sources': len(sources), 'artifacts': len(artifacts), 'evidence': len(evidence), 'gates': len(gates), 'harness': len(harness)})
save('checkpoint.json', checkpoint)

# New/modified text only; do not transform unrelated or binary files.
changed = subprocess.check_output(['git', 'diff', '--name-only', '-z'], cwd=REPO).decode('utf-8').split('\0')
new = subprocess.check_output(['git', 'ls-files', '--others', '--exclude-standard', '-z'], cwd=REPO).decode('utf-8').split('\0')
text_count = 0
for name in set(changed + new):
    path = REPO / name
    if path.is_file() and path.suffix in ['.md', '.json', '.rs', '.ts', '.tsx', '.mjs', '.ps1', '.py', '.sql']:
        text = path.read_text(encoding='utf-8-sig')
        assert not any(line.endswith((' ', '\t')) for line in text.splitlines()), name
        text_count += 1
for path in GUIDE.glob('*.json'):
    read(path)
for item in sources:
    assert digest(REPO / item['path']) == item['sha256']
for item in harness:
    assert digest(GUIDE / item['path']) == item['sha256']
for item in artifacts:
    assert digest(Path(item['base']) / item['path']) == item['sha256']
for item in evidence:
    assert digest(Path(item['base']) / item['path']) == item['sha256']
for args in [['git', 'diff', '--check'], ['git', 'diff', '--cached', '--check']]:
    subprocess.run(args, cwd=REPO, check=True)

manifest_names = ['source-inputs.json', 'artifact-manifest.json', 'evidence-manifest.json', 'harness-inputs.json', 'gates.json', 'gate-records.json']
record = {'pass': True, 'sources': len(sources), 'artifacts': len(artifacts), 'evidence': len(evidence), 'harness': len(harness), 'gates': len(gates), 'currentBuildCases': len(cases), 'newOrChangedTextWhitespacePass': text_count, 'jsonReadback': 'PASS', 'trackedAndCachedWhitespace': 'PASS', 'manifestSha256': {name: digest(GUIDE / name) for name in manifest_names}, 'at': datetime.datetime.now(datetime.timezone.utc).isoformat()}
save('record-verification.json', record)
print(json.dumps(record, ensure_ascii=False))
