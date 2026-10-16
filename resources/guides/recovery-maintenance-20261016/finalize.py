"""Preserve owned development evidence; never operate services or databases."""
from pathlib import Path
import base64
import datetime
import hashlib
import json
import os
import shutil
import subprocess

repo = Path(__file__).resolve().parents[3]
guide = Path(__file__).resolve().parent
runtime = repo / 'resources/verification/recovery-maintenance-20261016'
previous = repo / 'resources/guides/feature-restore-guard-20261016'
baseline = 'd7c415ff6fa8c65ef6ac704d13e003b4350a5275'


def read(path):
    return json.loads(path.read_text(encoding='utf-8-sig'))


def write(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')


def sha(path):
    h = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''):
            h.update(chunk)
    return h.hexdigest()


def copy_exact(source, destination):
    if destination.exists():
        assert sha(source) == sha(destination), str(destination)
    else:
        shutil.copyfile(source, destination)


assert read(runtime / 'shutdown.json')['pass']
cases = read(runtime / 'browser-results.json')
assert len(cases) == len({x['name'] for x in cases}) == 14
assert all(x['pass'] for x in cases)
outcomes = read(runtime / 'database-outcomes.json')
assert outcomes['original'] == {'id': 1, 'name': 'preserved', 'geometry': 'SRID=4326;POINT(127 37)'}
assert outcomes['rows'] == 4 and outcomes['receipts'] == 2
assert set(outcomes['activeLocks'].values()) == {0}
assert outcomes['recovery']['phase'] == 'normal' and outcomes['recovery']['externalMatches']
assert len({x['actor'] for x in outcomes['events'] if x['action'] != 'migration'}) == 2

required = ['admin-intent-resume', 'admin-server-tests', 'admin-lint', 'admin-lint-final',
            'admin-lint-adoption', 'admin-binding-tests', 'admin-binding-lint', 'admin-layout-lint',
            'admin-build-bound', 'admin-build-layout', 'rust-debug-resume', 'rust-debug-server-final',
            'compat-bins', 'catalog-compat-doc', 'compat-symlink-file', 'compat-symlink-parent',
            'compat-symlink-output', 'rust-release', 'rust-clippy-final', 'native-build',
            'browser', 'ui-evidence', 'ui-layout']
for name in required + [f'rust-release-final-{i}' for i in range(6)]:
    receipt = read(runtime / (name + '.json'))
    assert receipt['exit'] == 0, name
    assert receipt['sha256'] == sha(runtime / (name + '.log')), name
assert 'recovery_control_requires_native_administrator_and_valid_cas_input ... ok' in (runtime / 'rust-debug-server-final.log').read_text(encoding='utf-8')
assert 'recovery_control_requires_native_administrator_and_valid_cas_input ... ok' in (runtime / 'rust-release-final-4.log').read_text(encoding='utf-8')

# Keep Next's generated include edits distinct from the original compiler contract.
config = repo / 'apps/admin/tsconfig.json'
original = subprocess.check_output(['git', 'show', 'HEAD:apps/admin/tsconfig.json'], cwd=repo)
old, current = json.loads(original), read(config)
assert old['compilerOptions'] == current['compilerOptions'] and old['exclude'] == current['exclude']
added = [x for x in current['include'] if x not in old['include']]
assert all(x.startswith('.runtime/recovery-maintenance-20261016/') for x in added)
copy_exact(guide / 'tsconfig-build-adjustment.json', guide / 'tsconfig-build-adjustment-first.json')
write(guide / 'tsconfig-build-adjustment-final.json', {'compilerOptionsIdentical': True, 'excludeIdentical': True, 'generatedIncludesOnly': added, 'restoredOriginalBytes': True})
config.write_bytes(original)

# Refresh unused reference provenance, without recompiling identical route content.
reference = repo / 'apps/admin/lib/help/rest-routes.json'
before = read(reference)
subprocess.run(['node', 'apps/admin/scripts/generate-rest-reference.mjs'], cwd=repo, check=True)
after = read(reference)
assert before['routes'] == after['routes']
consumer = (repo / 'apps/admin/components/rest-api-help.tsx').read_text(encoding='utf-8')
assert 'restReference.routes' in consumer and 'sourceSha256' not in consumer
subprocess.run(['node', 'apps/admin/scripts/generate-rest-reference.mjs', '--check'], cwd=repo, check=True)
metadata_record = guide / 'reference-metadata-check.json'
if metadata_record.exists():
    assert read(metadata_record)['currentSourceSha256'] == after['sourceSha256']
else:
    committed_reference = json.loads(subprocess.check_output(['git', 'show', 'HEAD:apps/admin/lib/help/rest-routes.json'], cwd=repo))
    assert committed_reference['routes'] == after['routes']
    write(metadata_record, {'routesIdentical': len(after['routes']), 'oldSourceSha256': committed_reference['sourceSha256'], 'currentSourceSha256': after['sourceSha256'], 'onlyUnusedProvenanceChanged': True, 'rebuildRequired': False, 'compiledReferenceProvenanceIsHistorical': True, 'consumer': 'rest-api.ts re-export -> rest-api-help.tsx reads routes only'})

native = runtime / 'payload/tastegeo-server.exe'
old_admin = runtime / 'admin-before-comparison-layout'
final_admin = repo / 'apps/admin/.runtime/recovery-maintenance-20261016/standalone'
build_path = '.runtime/recovery-maintenance-20261016/BUILD_ID'
old_id, final_id = [(p / build_path).read_text().strip() for p in (old_admin, final_admin)]
assert old_id != final_id
assert all(c['nativeSha256'] == sha(native) for c in cases)
assert all(c['adminBuildId'] == old_id for c in cases[:-1]) and cases[-1]['adminBuildId'] == final_id
write(guide / 'admin-build-bindings.json', {'priorBuildId': old_id, 'priorFullArtifact': str(old_admin), 'finalBuildId': final_id, 'finalFullArtifact': str(final_admin), 'bindings': [{'name': c['name'], 'buildId': c['adminBuildId'], 'nativeSha256': c['nativeSha256']} for c in cases], 'scope': '13 cases on prior bound Admin; layout-only reverse hash proof permits reuse; final layout case on final Admin; all cases on same Native'})

# Existing evidence remains byte-identical; its acceptance scope stays historical.
preserved = {}
for name, base in [('artifact-manifest.json', None), ('evidence-manifest.json', repo / 'resources/verification/feature-restore-guard-20261016')]:
    rows = read(previous / name)
    for item in rows:
        path = (Path(item['base']) if base is None else base) / item['path']
        if 'sha256' in item:
            assert sha(path) == item['sha256'], str(path)
        elif 'symlink' in item:
            assert os.readlink(path) == item['symlink'], str(path)
    preserved[name] = len(rows)
write(guide / 'prior-preservation.json', {'pass': True, 'verified': preserved, 'scope': 'existing retained artifacts and raw evidence only; earlier source versions and validation boundaries are unchanged'})

for path in runtime.iterdir():
    if path.is_file() and path.suffix == '.png':
        copy_exact(path, guide / path.name)
for name in ['browser-results.json', 'database-outcomes.json', 'processes-first.json', 'processes.json',
             'pg-maintenance-restart.json', 'browser-draft-storage.json', 'shutdown.json',
             'shutdown-before-layout.json', 'resume-bom-failure.json']:
    copy_exact(runtime / name, guide / name)

gates, records = [], []
for path in sorted(runtime.glob('*.json')):
    item = read(path)
    if isinstance(item, dict) and {'started', 'ended', 'exit', 'sha256', 'args'} <= item.keys():
        log = path.with_suffix('.log')
        assert item['sha256'] == sha(log), str(log)
        gates.append(item)
        records.append({'path': log.name, 'sha256': sha(log), 'base64': base64.b64encode(log.read_bytes()).decode()})
write(guide / 'gates.json', gates)
write(guide / 'gate-records.json', records)

artifacts = []
for base in [runtime / 'payload', old_admin, final_admin]:
    for path in sorted(base.rglob('*')):
        if path.is_symlink():
            artifacts.append({'base': str(base), 'path': str(path.relative_to(base)), 'symlink': os.readlink(path)})
        elif path.is_file():
            artifacts.append({'base': str(base), 'path': str(path.relative_to(base)), 'bytes': path.stat().st_size, 'sha256': sha(path)})
write(guide / 'artifact-manifest.json', artifacts)
evidence = [{'path': p.name, 'sha256': sha(p)} for p in sorted(runtime.iterdir()) if p.is_file() and p.suffix in {'.json', '.log', '.jsonl', '.png', '.sql'}]
write(guide / 'evidence-manifest.json', evidence)

if not (guide / 'source-inputs-initial.json').exists():
    copy_exact(guide / 'source-inputs.json', guide / 'source-inputs-initial.json')
paths = {x['path'] for x in read(previous / 'source-inputs.json')}
for name in subprocess.check_output(['git', 'ls-files', '-co', '--exclude-standard'], cwd=repo, text=True).splitlines():
    if name.startswith(('crates/', 'apps/admin/')) and not name.endswith('.md'):
        paths.add(name)
sources = [{'path': name, 'sha256': sha(repo / name)} for name in sorted(paths) if (repo / name).is_file()]
write(guide / 'source-inputs.json', sources)
harness = [{'path': p.name, 'sha256': sha(p)} for p in sorted(guide.iterdir()) if p.suffix in {'.mjs', '.ps1', '.sql', '.py'}]
write(guide / 'harness-inputs.json', harness)

summary = {'status': 'DEV_VERIFIED_RECOVERY_MAINTENANCE', 'baseline': baseline, 'currentHead': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=repo, text=True).strip(), 'version': '0.2.9', 'uncommitted': True, 'nativeSha256': sha(native), 'adminBuildId': final_id, 'priorAdminBuildId': old_id, 'coreCases': 12, 'additionalUiCases': 2, 'caseCount': len(cases), 'rustDistinctDebug': 1001, 'rustDistinctRelease': 1001, 'rustIgnoredPerConfiguration': 28, 'rustReuse': 'initial workspace1000; unaffected720 plus final PostGIS26 and final Server255; source-changing resumes only', 'adminDistinctTests': 263, 'adminReuse': 'root259 with 4 permission failures resumed, server2, binding2; unchanged behavior retained across presentation-only change', 'sources': len(sources), 'artifacts': len(artifacts), 'evidence': len(evidence), 'gates': len(gates), 'harness': len(harness), 'operationalDataUsed': False, 'ownedEnvironmentStopped': True, 'updated': datetime.datetime.now(datetime.timezone.utc).isoformat()}
write(guide / 'checkpoint.json', summary)
print(json.dumps(summary, ensure_ascii=False))
