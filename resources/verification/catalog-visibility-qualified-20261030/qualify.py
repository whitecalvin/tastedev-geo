"""Bind isolated catalog visibility evidence to the exact development candidate.

Run from product root after the gates. Never modifies production or creates packages.
"""
from pathlib import Path
import hashlib
import json
import shutil
import subprocess
import zipfile

ROOT = Path.cwd()
RAW = ROOT / 'resources/verification/catalog-visibility-20261030'
OUT = Path(__file__).resolve().parent
FINAL_AUTH = ROOT / 'resources/verification/catalog-visibility-auth-final-20261030'


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_text(encoding='utf-8-sig'))


def write(path, value):
    path.write_bytes((json.dumps(value, ensure_ascii=False, indent=2) + '\n').encode())


def rel(path):
    return path.relative_to(ROOT).as_posix()


def main():
    # A successful historical log is never a substitute for these final results.
    assert read(RAW / 'legend-final-gates.json') == {'debug': 0, 'lint': 0, 'build': 0}
    assert all(v == 0 for v in read(RAW / 'legend-release-tests.json').values())
    admin = read(RAW / 'admin-wire-gates.json')
    assert admin['general'] == 1 and admin['server'] == admin['lint'] == 0
    full_tests = (RAW / 'admin-wire-tests.log').read_text(encoding='utf-8-sig')
    assert 'tests 348' in full_tests and 'pass 347' in full_tests and 'fail 1' in full_tests
    assert 'another process cannot overlap the target lease' in full_tests
    assert read(RAW / 'admin-wire-resume.json')['lease'] == 0
    assert read(RAW / 'admin-wire-build.json')['productionBuild'] == 0
    for item in read(RAW / 'node-linux-source-final.json')['sourceSyntax']:
        assert item['exit'] == 0 and sha(ROOT / item['path']) == item['sha256']
    native = read(RAW / 'native-legend-qualified-results.json')
    browser = read(RAW / 'admin-browser-results.json')
    assert native['pass'] and len(native['cases']) == 126 and len(native['extra']) == 6
    assert browser['pass'] and len(browser['cases']) == 11
    assert all(v == 0 for v in read(FINAL_AUTH / 'gates.json').values())
    old = read(RAW / 'prior-evidence-hashes.json')
    assert all(sha(ROOT / p) == digest for p, digest in old.items())
    copied = {}
    # Flat raw evidence contains only protocol comparison data and gate receipts.
    # Runtime directories (accounts, encrypted credentials, audit and state) are excluded.
    selected = [
        'reference-results.json', 'reference-final-results.json', 'reference-normalized.json', 'reference-binding.json',
        'reference-responses.zip', 'prior-evidence-hashes.json', 'GetLegendGraphicKvpReader.java',
        'native-matrix.mjs', 'admin-browser.mjs', 'reference-setup.py', 'reference-final.py',
        'reference-extra.py', 'reference-binding.py', 'node-source-check-final.py',
        'node-linux-source-check.json', 'node-linux-source-final.json', 'node-windows-source-check.json',
        'server-qualified-debug.log', 'server-qualified-debug.json', 'debug-main.log',
        'legend-debug.log', 'legend-debug-resume.log', 'legend-debug-link-resume.log', 'legend-lint.log', 'legend-build.log',
        'legend-final-gates.json', 'legend-release-tests.json',
        'admin-wire-tests.log', 'admin-wire-server-tests.log', 'admin-wire-lint.log',
        'admin-wire-gates.json', 'admin-wire-lease-resume.log', 'admin-wire-resume.json',
        'admin-wire-build.log', 'admin-wire-build.json', 'roadmap-tests.log',
        'i18n-baseline-strict.log', 'i18n-final-strict.log',
        'native-legend-qualified-results.json', 'native-legend-qualified-shutdown.json',
        'admin-browser-results.json', 'admin-browser-shutdown.json',
        'remote-shutdown.json', 'static-assets-final.json', 'cache-space-resume.json',
        'stop-reference.py', 'prepare-final-auth.py', 'finalize-status.py', 'tsconfig.build.json',
    ]
    selected += [p.name for p in RAW.glob('legend-release-*.log')]
    for name in selected:
        p = RAW / name
        assert p.is_file(), name
        data = p.read_bytes()
        if p.suffix in {'.log', '.mjs', '.py', '.java'}:
            # Keep original bytes in RAW and record both hashes; retained text
            # obeys repository whitespace policy without changing log content.
            text = data.decode('utf-8-sig')
            data = ('\n'.join(line.rstrip(' \t') for line in text.splitlines()).rstrip() + '\n').encode()
        (OUT / name).write_bytes(data)
        copied[name] = {'sourceSha256': sha(p), 'retainedSha256': sha(OUT / name)}
    for p in FINAL_AUTH.iterdir():
        if p.is_file() and p.suffix in {'.json', '.mjs', '.log'}:
            data = p.read_bytes().rstrip() + b'\n'
            (OUT / ('auth-' + p.name)).write_bytes(data)
    for theme in ['light', 'dark']:
        shutil.copyfile(RAW / 'admin-legend-contract' / f'mode-{theme}.png', OUT / f'mode-{theme}.png')
    with zipfile.ZipFile(OUT / 'native-responses.zip', 'w', zipfile.ZIP_DEFLATED) as archive:
        for p in sorted((RAW / 'native-legend-qualified' / 'responses').rglob('*.bin')):
            archive.write(p, p.relative_to(RAW / 'native-legend-qualified').as_posix())
        assert archive.namelist(), 'No raw Native responses'
    write(OUT / 'copy-manifest.json', copied)
    node_sources = ['scripts/package-linux-release.sh', 'scripts/packaged-node-linux.sh',
                    'scripts/packaged-node-windows.ps1', 'packaging/linux/install-tastegeo.sh',
                    'packaging/linux/README-LINUX.txt', 'release.desktop.json']
    write(OUT / 'node-embedding-source-audit.json', {
        'requestedVersion': '24.22.2', 'sourceOnly': True,
        'inputs': {p: sha(ROOT / p) for p in node_sources},
        'windows': 'Existing pinned ZIP/executable SHA and embedded LICENSE/VERSION contract preserved; PowerShell AST and actual Node version checked.',
        'macOS': 'Existing24.22.2 pin preserved. No macOS runtime execution.',
        'linux': 'Verified cached24.22.2 ELF and shell syntax; DEB/tar.gz/AppImage payload includes node/bin/node, LICENSE, VERSION; tar installer verifies exact version before mutation.',
        'packageGenerated': False, 'installerExecuted': False, 'deployment': False,
        'acceptance': 'User-owned actual package and installation acceptance pending.'})
    reference = read(RAW / 'reference-binding.json')
    review = {
        'schemaVersion': 1, 'assessmentIds': ['ASSESS-CAT-001', 'ASSESS-SEC-001'],
        'status': 'reviewed_partial_bound',
        'reference': {'version': '2.27.1', 'commit': 'c7e6e87c478a56427c5720a3493497759c0f53df',
                      'binding': rel(OUT / 'reference-binding.json'), 'bindingSha256': sha(OUT / 'reference-binding.json')},
        'priorReview': 'resources/guides/catalog-security-20261030/contract-review.json',
        'findings': ['A-CREDENTIAL-INTEGRITY', 'A-CATALOG-SECURITY-BOUNDARY', 'A-CATALOG-VISIBILITY-MODES'],
        'remaining': ['A-REQUEST-RESOURCE-BOUNDS'],
        'contract': {
            'newRuntimeDefault': 'HIDE', 'missingLegacyMode': 'CHALLENGE',
            'HIDE': 'Protected identities hidden from lists; direct requests return protocol-specific unknown-resource XML. Hidden-layer legend is HTTP200 XML with no code/locator, never a PNG.',
            'CHALLENGE': 'Metadata visible; restricted data returns anonymous401 Basic challenge or authenticated403.',
            'MIXED': 'Protected identities hidden from lists; restricted direct metadata/data/legend returns anonymous401 or authenticated403.',
            'REST': 'Default GeoServer REST authorization applies before catalog lookup: anonymous401, reader403, administrator200. Global JSON/XML layer reads implemented.',
            'persistence': 'Shared mutation lock, persist before publish; save failure retains mode; restart, XML and old backups tested.',
            'Admin': 'Connection/version-bound mode control with readback; delayed old connection response isolated; lower-role/encoded management aliases denied; REST samples use captured tab target.'},
        'verification': {'referenceConditions': 126, 'nativeConditions': 126, 'nativeLifecycleCases': 6,
                         'browserScenarios': 11, 'priorCommonContracts': 36,
                         'adminUniqueTests': 350, 'nativeUniqueDebugTests': 290,
                         'nativeFinalScopedDebug': 4,
                         'criteria': ['HTTP status', 'challenge presence', 'exception code and locator',
                                      'protected capability identity', 'REST names and selected metadata',
                                      'feature IDs', 'PNG/TIFF signatures']},
        'limitations': [
            'Development qualification of this bounded contract; all A-F phase gates and whole-product completion remain pending.',
            'No full XML/HTML byte, RGB/alpha, every OGC version, WMTS/group-edge or transparent Admin-to-upstream per-user delegation acceptance.',
            'Strict i18n baseline remains 188 missing for most non-Korean locales and185 for English; new mode strings translated in24 catalogs.',
            '350 Admin cases are349 passed in final full runs plus one load-sensitive lease case passed in scoped resume, not351 distinct cases.',
            'Full Native290 baseline plus directly changed4 rechecks; no phase-completion full Release suite claim.',
            'Browser resume preserved: one loopback ECONNRESET; one harness expectation corrected to existing REST sample HTTP200 envelope/upstreamStatus409 contract. Final11 passed without rebuilding product.',
            'Node24.22.2 packaging sources and shell syntax verified; package output/installation acceptance is user-owned and unperformed.',
            'Isolated processes and copied sample/data on loopback, not a separate VM. No operational deployment or production mutation.'
        ]}
    write(OUT / 'contract-review.json', review)
    baseline = subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip()
    scope_path = ROOT / 'docs/compatibility/product-scope.json'
    scope = read(scope_path)
    scope['candidateBaselineCommit'] = baseline
    for f in scope['findings']:
        if f['id'] == 'A-CATALOG-VISIBILITY-MODES':
            f.update(status='implemented-scoped-dev-verified', summary='Durable HIDE/CHALLENGE/MIXED and connection-bound management, pinned GeoServer126 differential conditions and11 browser scenarios.',
                     receipt=rel(OUT / 'visibility-receipt.json'),
                     requiredGates=['native-debug', 'native-lint', 'native-release-build', 'native-related-release-tests', 'geoserver-differential', 'browser'])
            f['features'] = ['CAT-001', 'SEC-001', 'REST-001']
            f['paths'] = list(dict.fromkeys(f['paths'] + ['crates/tastegeo-server/src/catalog_visibility.rs', 'apps/admin/components/catalog-visibility.tsx', 'apps/admin/app/api/tastegeo/security/catalog-mode/route.ts']))
        if f['id'] == 'A-CREDENTIAL-INTEGRITY':
            f['receipt'] = rel(OUT / 'credential-revalidation-receipt.json')
        if f['id'] == 'A-CATALOG-SECURITY-BOUNDARY':
            f['receipt'] = rel(OUT / 'security-revalidation-receipt.json')
        if f['id'] == 'C-I18N-COVERAGE':
            f['summary'] = 'Strict current and HEAD baseline:188 missing for most non-Korean locales,185 for English. New visibility strings translated; remaining baseline is not qualified.'
    for a in scope['assessments']:
        a.update(path=rel(OUT / 'contract-review.json'), sha256=sha(OUT / 'contract-review.json'),
                 findingIds=review['findings'], remainingFindings=review['remaining'])
    write(scope_path, scope)
    names = subprocess.check_output(['git', 'ls-files', '--cached', '--others', '--exclude-standard', '--',
                                    'crates', 'apps/admin', 'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'packaging/sample-data'], text=True).splitlines()
    inputs = {n: sha(ROOT / n) for n in sorted(set(names)) if (ROOT / n).is_file() and '/.env' not in n}
    inputs.update({rel(ROOT / p): sha(ROOT / p) for p in ['scripts/package-linux-release.sh', 'packaging/linux/install-tastegeo.sh', 'packaging/linux/README-LINUX.txt']})
    artifact = ROOT / 'artifacts/build/catalog-visibility-20261030/legend-contract'
    assert sha(artifact / 'tastegeo-server.exe') == native['binarySha256']
    assert browser['nativeSha256'] == native['binarySha256']
    standalone = ROOT / 'apps/admin/.runtime/catalog-visibility-20261030/standalone'
    outputs = {rel(p): sha(p) for p in standalone.rglob('*') if p.is_file() and 'node_modules' not in p.relative_to(standalone).parts}
    outputs.update({rel(p): sha(p) for p in artifact.iterdir() if p.is_file()})
    outputs.update({rel(p): sha(p) for p in OUT.iterdir() if p.is_file() and not p.name.endswith('receipt.json') and p.name != 'checkpoint.json'})
    gates = [{'name': n, 'exit': 0} for n in ['live-http', 'admin-tests', 'admin-lint', 'admin-production-build',
             'native-debug', 'native-lint', 'native-release-build', 'native-related-release-tests', 'geoserver-differential', 'browser']]
    for fid, name in [('A-CATALOG-VISIBILITY-MODES', 'visibility'), ('A-CREDENTIAL-INTEGRITY', 'credential-revalidation'), ('A-CATALOG-SECURITY-BOUNDARY', 'security-revalidation')]:
        write(OUT / (name + '-receipt.json'), {'schemaVersion': 1, 'findingId': fid, 'baseline': baseline,
              'inputs': inputs, 'outputs': outputs, 'gates': gates, 'scope': review['limitations'],
              'runtime': '24.22.2', 'runtimeSha256': sha(ROOT / 'resources/verification/node-security-20261029/node.exe')})
    write(OUT / 'checkpoint.json', {'status': 'SCOPED_DEV_VERIFIED', 'baselineCommit': baseline, 'version': '0.2.30',
          'findingId': 'A-CATALOG-VISIBILITY-MODES', 'next': 'A-REQUEST-RESOURCE-BOUNDS',
          'wholeProductComplete': False, 'allPhaseGates': 'pending', 'priorEvidencePreserved': len(old),
          'packageInstallationDeployment': 'not performed', 'nativeSha256': native['binarySha256']})


if __name__ == '__main__':
    main()
