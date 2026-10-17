"""Seal development evidence; never start processes or rebuild products."""
import base64
import hashlib
import gzip
import json
import re
import shutil
import subprocess
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
GUIDE = Path(__file__).resolve().parent
RAW = ROOT / 'resources/verification/recovery-set-20261017'
OLD = ROOT / 'resources/guides/recovery-coverage-20261017'


def read(path):
    return json.loads(path.read_text(encoding='utf-8-sig'))


def write(name, value):
    (GUIDE / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n', encoding='utf8')


def sha(path):
    h = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1048576), b''):
            h.update(chunk)
    return h.hexdigest()


def entries(base, paths):
    return [{'base': str(base), 'path': p.relative_to(base).as_posix(), 'bytes': p.stat().st_size, 'sha256': sha(p)} for p in sorted(paths) if p.is_file()]


prior = read(OLD / 'record-verification.json')
for name, expected in prior['manifestSha256'].items():
    assert sha(OLD / name) == expected, name
preserved = {}
for name in ['artifact-manifest.json', 'evidence-manifest.json', 'harness-inputs.json']:
    rows = read(OLD / name)
    for row in rows:
        p = Path(row['base']) / row['path'] if 'base' in row else OLD / row['path']
        assert sha(p) == row['sha256'], str(p)
    preserved[name] = len(rows)
assert subprocess.run(['git', 'diff', '--quiet', 'HEAD', '--', str(OLD)], cwd=ROOT).returncode == 0
write('prior-preservation.json', {'pass': True, 'sealedManifests': len(prior['manifestSha256']), 'unchanged': preserved, 'priorTrackedGuideUnchanged': True, 'newUnreferencedHelpReceipts': 'See execution-notes.md; no prior bytes changed.'})

paths = {r['path'] for r in read(OLD / 'source-inputs.json')}
paths.update(subprocess.check_output(['git', 'ls-files', '--others', '--exclude-standard', 'crates', 'apps/admin'], cwd=ROOT, text=True).splitlines())
# Status and documentation prose do not invalidate compiled product outputs.
paths = sorted(p for p in paths if (ROOT / p).is_file() and Path(p).suffix not in {'.md'})
write('source-inputs.json', [{'path': p, 'sha256': sha(ROOT / p)} for p in paths])
write('documentation-inputs.json', [{'path': p.relative_to(ROOT).as_posix(), 'sha256': sha(p)} for p in [ROOT/'IMPLEMENTATION_PLAN.md', ROOT/'IMPLEMENTATION_STATUS.md', ROOT/'RELEASE_READINESS.md', ROOT/'apps/admin/IMPLEMENTATION_STATUS.md']])

gates, logs = [], []
for p in sorted(RAW.glob('*.json')):
    record = read(p)
    if not isinstance(record, dict) or not {'name', 'file', 'args', 'exit', 'sha256'} <= record.keys():
        continue
    log = RAW / (record['name'] + '.log')
    assert sha(log) == record['sha256'], log.name
    for snapshot in record.get('snapshots', []):
        assert sha(Path(snapshot['target'])) == snapshot['sha256']
    gates.append(record)
    logs.append({'base': str(RAW), 'path': log.name, 'sha256': sha(log), 'base64': base64.b64encode(log.read_bytes()).decode('ascii')})
write('gates.json', gates)
write('gate-records.json', logs)
for name in ['browser-results.json', 'database-outcomes.json', 'business-state.json', 'processes.json', 'processes-first.json', 'shutdown-state-readback.json', 'source-set.json', 'source-manifest.json']:
    shutil.copy2(RAW/name, GUIDE/name)
# Preserve exact backup bytes in a binary fixture; no newline normalization.
backup_bytes = (RAW/'source-backup.sql').read_bytes()
(GUIDE/'source-backup.sql.gz').write_bytes(gzip.compress(backup_bytes, mtime=0))
assert gzip.decompress((GUIDE/'source-backup.sql.gz').read_bytes()) == backup_bytes
for p in RAW.glob('*.png'):
    shutil.copy2(p, GUIDE/p.name)
results = read(RAW/'browser-results.json')
assert len(results) == 12 and all(r['pass'] for r in results)
assert read(RAW/'shutdown-state-readback.json')['pass']
processes = read(RAW/'processes.json')
first = read(RAW/'processes-first.json')
assert processes['nativeSha256'] == first['nativeSha256']
assert processes['adminEntrySha256'] == first['adminEntrySha256']
assert sha(RAW/'payload/tastegeo-server.exe') == processes['nativeSha256']
assert sha(RAW/'source-backup.sql') == read(RAW/'source-set.json')['backupSha256']
assert sha(RAW/'source-set.json') == read(RAW/'browser-results.json')[1]['details']['setSha256']
build = ROOT/'apps/admin/.runtime/recovery-set-20261017'
artifacts = entries(RAW/'payload', (RAW/'payload').rglob('*'))
artifacts += entries(build/'standalone', (build/'standalone').rglob('*'))
artifacts += entries(build, [build/'BUILD_ID'])
pg = ROOT/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
artifacts += entries(pg, [pg/name for name in ['postgres.exe', 'psql.exe', 'pg_dump.exe', 'pg_ctl.exe', 'createdb.exe']])
write('artifact-manifest.json', artifacts)
evidence = entries(RAW, (p for p in RAW.iterdir() if p.is_file()))
write('evidence-manifest.json', evidence)

assert read(RAW/'rust-release.json')['exit'] == 0
release = (RAW/'rust-release.log').read_text(encoding='utf8')
assert sum(map(int, re.findall(r'test result: ok\. (\d+) passed', release))) == 1010
for name in ['rust-debug-remainder', 'rust-debug-compat-resume', 'rust-debug-compat-bins', 'rust-debug-postgis-final', 'rust-clippy-resume', 'native-build', 'admin-tests-storage-resume', 'admin-server-tests', 'admin-lint', 'admin-build', 'business-resume', 'business-anchor', 'ui-controls', 'shutdown']:
    assert read(RAW/(name+'.json'))['exit'] == 0, name
write('environment-contract.json', {'tools': {'rust': '1.99.0-x86_64-pc-windows-msvc', 'node': 'v24.11.1', 'postgres': '18.0'}, 'ports': {'admin': 3308, 'native': 6910, 'proxy': 6911, 'postgis': 5590}, 'loopbackOnly': True, 'ambientProductDatabaseIdpEnvironmentScrubbed': True, 'runtimeCwdBlankEnv': True, 'credentials': 'isolated fixture identities only; real values never recorded', 'databaseRoles': ['geo_set_owner fixture owner', 'geo_set_app least privilege'], 'sourceCopyDatabase': 'geo_set_original', 'operatorMigration': 'apps/admin/docs/RECOVERY_SET_SCHEMA.sql', 'anchorOutsideDbAndDataDir': True, 'operationalDataUsed': False})
write('checkpoint.json', {'status': 'DEV_VERIFIED_RECOVERY_SET', 'baseline': '86e8adaa56bf79612705592488bae8a34c07f5b3', 'version': '0.2.11', 'uncommitted': True, 'nativeSha256': processes['nativeSha256'], 'adminBuildId': (build/'BUILD_ID').read_text().strip(), 'debug': {'distinctPass': 1010, 'ignored': 28, 'finalScopedPostgis': 27}, 'release': {'distinctPass': 1010, 'ignored': 28}, 'adminDistinctPass': 268, 'actualCases': 12, 'additionalControlsCaptures': 2, 'shutdown': 'PASS command plus independent4-port readback', 'lastFixture': 'maintenance/BACKUP_CONFIRMED after UI controls; earlier primary outcomes needs_verification preserved', 'next': 'User review/explicit commit, then exact-commit independent QA. No installer/release/operational continuation.', 'at': datetime.now(timezone.utc).isoformat()})
harness = [{'path': p.name, 'sha256': sha(p)} for p in sorted(GUIDE.iterdir()) if p.suffix in {'.mjs', '.ps1', '.sql', '.py'}]
write('harness-inputs.json', harness)
for name in ['source-inputs.json', 'artifact-manifest.json', 'evidence-manifest.json', 'harness-inputs.json']:
    for row in read(GUIDE/name):
        base = Path(row['base']) if 'base' in row else (ROOT if name == 'source-inputs.json' else GUIDE)
        assert sha(base/row['path']) == row['sha256']
for row in logs:
    assert hashlib.sha256(base64.b64decode(row['base64'])).hexdigest() == row['sha256']
sealed = ['source-inputs.json', 'artifact-manifest.json', 'evidence-manifest.json', 'harness-inputs.json', 'gates.json', 'gate-records.json']
write('record-verification.json', {'pass': True, 'sources': len(paths), 'artifacts': len(artifacts), 'evidence': len(evidence), 'harness': len(harness), 'gates': len(gates), 'actualCases': len(results), 'priorPreservation': preserved, 'manifestSha256': {name: sha(GUIDE/name) for name in sealed}, 'at': datetime.now(timezone.utc).isoformat()})
print(json.dumps({'pass': True, 'sources': len(paths), 'artifacts': len(artifacts), 'evidence': len(evidence), 'gates': len(gates), 'actualCases': len(results)}))
