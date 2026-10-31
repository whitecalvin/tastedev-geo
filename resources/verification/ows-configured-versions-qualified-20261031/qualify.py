"""Bind scoped configured-version evidence; never mutate historical records."""
import hashlib
import json
from pathlib import Path
import shutil
import zipfile

ROOT = Path(__file__).resolve().parents[3]
RAW = Path(__file__).resolve().parent
OLD = ROOT / 'resources/verification/ows-exceptions-qualified-20261030'
OUT = ROOT / 'resources/verification/ows-configured-versions-qualified-20261031'
OUT.mkdir(exist_ok=True)


def sha(p):
    return hashlib.file_digest(Path(p).open('rb'), 'sha256').hexdigest()


def read(p):
    return json.loads(Path(p).read_text(encoding='utf-8'))


def write(p, value):
    Path(p).write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')


def local(p):
    return ROOT / p


historical = read(RAW / 'preservation-before.json')
assert all(local(p).is_file() and sha(local(p)) == h for p, h in historical.items())
core = read(OLD / 'core-equivalence.json')
runtime = ROOT / 'resources/verification/reference3-runtime-20261030/runtime'
assert all(sha(runtime / p) == h for p, h in core['libraries'].items())
launcher = read(OLD / 'launcher-build.json')
assert all(sha(p) == h for p, h in launcher['inputs'].items())
assert sha(runtime.parent / 'launcher/ReferenceServer.class') == launcher['classSha256']
original = Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver')
assert sha(original / 'src/web/app/target/geoserver.war') == core['artifactSha256']
before = read(RAW / 'admin-build-before.json')
assert all(sha(local(p)) == h for p, h in before.items())
for name in ['core-equivalence.json', 'launcher-build.json', 'contract-source-binding.json']:
    shutil.copyfile(OLD / name, OUT / name)
native = ROOT / 'artifacts/build/ows-configured-versions-20261031/final-r2/tastegeo-server.exe'
native_hash = sha(native)
assert native_hash == '2e7b02614e0a70dbe7ceacea750848eca2a7c4b2fd43b16da7e6df7c68d1d999'
node = ROOT / 'resources/verification/node-security-20261029/node.exe'
assert sha(node) == '1c331340fa6cac5e4294725959070a143fa0507195a78ad77eed7943f719aac9'
admin = ROOT / 'apps/admin/.runtime/configured-versions-20261031/standalone'
assert (admin / '.runtime/configured-versions-20261031/BUILD_ID').read_text().strip() == 'l7UzGMvvnU9FlmMIjM9IE'
for n in ['native-configured-results.json', 'final-results.json', 'native-final-results.json',
          'http-final-results.json', 'admin-browser-results.json', 'native-import-results.json']:
    data = read(RAW / n)
    assert native_hash in [data.get(k) for k in ['nativeSha256', 'exeSha256', 'binarySha256']]
    assert data.get('different', 0) == 0 and data.get('pass', True)
    if 'adminBuildId' in data:
        assert data['adminBuildId'] == 'l7UzGMvvnU9FlmMIjM9IE'
for p in RAW.glob('*-shutdown.json'):
    data = read(p)
    assert data.get('ownedProcessesExited', data.get('exited', True)), p.name

# Explicit root-only public evidence: never copy fixture state, users, cookies or spool.
names = [p.name for p in RAW.iterdir() if p.is_file() and p.suffix in {'.py', '.mjs', '.log', '.zip'}]
names += ['admin-browser-results.json', 'admin-browser-shutdown.json', 'admin-build-before.json',
          'admin-build.json', 'admin-final-build.json', 'admin-display-build.json',
          'admin-first-build-invalidated.json', 'final-results.json', 'final-shutdown.json',
          'http-final-results.json', 'http-final-shutdown.json', 'native-configured-results.json',
          'native-configured-shutdown.json', 'native-final-results.json', 'native-final-shutdown.json',
          'native-import-results.json', 'native-import-shutdown.json', 'preservation-before.json',
          'reference-configured-valid.json', 'reference-configured.json', 'reference-extra.json',
          'reference-normalized.json', 'reference-probes.json', 'reference-results.json',
          'reference-updates.json', 'reference-xml.json', 'reference-shutdown.json',
          'reference-valid-shutdown.json', 'reference-xml-shutdown.json', 'reference-live-shutdown.json',
          'reuse-before.json']
for name in names:
    shutil.copyfile(RAW / name, OUT / name)
for p in (RAW / 'browser-final').glob('*.png'):
    # All captures contain fixture users/connections only, no operating secrets.
    shutil.copyfile(p, OUT / p.name)
with zipfile.ZipFile(OUT / 'native-response-bodies.zip', 'w', zipfile.ZIP_DEFLATED) as z:
    for folder in ['configured-final', 'final']:
        for p in (RAW / folder).rglob('*'):
            if p.is_file() and ('bodies' in p.parts or p.parent.name == 'responses'):
                z.write(p, p.relative_to(RAW).as_posix())
write(OUT / 'reference-reuse-audit.json', {
    'historicalFilesUnchanged': len(historical), 'librariesMatched': len(core['libraries']),
    'launcherInputsMatched': len(launcher['inputs']), 'originalWarUnchanged': True,
    'sourceHeadReadOnlyVerified': core['activeSourceCommit'],
    'qualification': 'Scoped core equivalence only; artifact revision is preserved, not rewritten.',
    'restoredAdminGeneratedInputs': before,
    'oldReferenceResponses': '168 baseline decisions reused only after core/JAR/host/input hashes matched; new117 measured from valid configured101 and XML16.',
    'invalidReferenceFixture': 'reference-configured.json/zip use wrong Version XML shape; preserved diagnostic capture ONLY, never expected results.'})
print(json.dumps({'historical': len(historical), 'libs': len(core['libraries']), 'publicFiles': len(list(OUT.iterdir()))}))
