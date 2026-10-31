"""Qualify the bounded Admin ingress work unit without changing operational state."""
from pathlib import Path
import hashlib
import json
import re
import shutil
import subprocess

ROOT = Path.cwd()
RAW = ROOT / 'resources/verification/request-resource-bounds-20261030'
AUTH = ROOT / 'resources/verification/request-resource-bounds-auth-fragmented-20261030'
OLD = ROOT / 'resources/verification/catalog-visibility-qualified-20261030'
OUT = Path(__file__).resolve().parent


def read(p):
    return json.loads(p.read_text(encoding='utf-8-sig'))


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def write(p, value):
    p.write_bytes((json.dumps(value, ensure_ascii=False, indent=2) + '\n').encode())


def rel(p):
    return p.relative_to(ROOT).as_posix()


def main():
    for name in ['admin-gates.json', 'help-gates.json', 'final-admin-gates.json', 'qualified-admin-resume.json', 'upstream-error-final.json', 'fragmented-gates.json', 'candidate-fragmented-gates.json']:
        assert all(v == 0 for v in read(RAW / name).values()), name
    live = read(RAW / 'candidate-fragmented-results.json')
    browser = read(RAW / 'admin-browser-results.json')
    assert live['pass'] and len(live['cases']) == 46
    assert browser['pass'] and len(browser['cases']) == 11
    assert len(read(AUTH / 'credential-store-after.json')['cases']) == 6
    assert len(read(AUTH / 'production-final-smoke.json')['cases']) == 5
    assert live['adminBuildId'] == browser['adminBuildId'] == (ROOT / 'apps/admin/.runtime/request-resource-bounds-20261030/BUILD_ID').read_text().strip()
    assert live['nativeSha256'] == browser['nativeSha256']
    reuse = read(RAW / 'native-reuse.json')
    assert all(sha(ROOT / n) == v for n, v in {**reuse['sourceSampleToolchainInputs'], **reuse['artifacts']}.items())
    assert all(sha(ROOT / n) == v for n, v in read(RAW / 'preservation-before.json').items())
    assert not read(RAW / 'local-process-final.json')['ownedNamedProcessesRemaining']
    for p in [RAW / 'candidate-fragmented-shutdown.json', RAW / 'admin-browser-shutdown.json', AUTH / 'credential-store-after-shutdown.json', AUTH / 'production-final-shutdown.json']:
        assert all(v is True for k, v in read(p).items() if k.startswith('owned') or k.endswith('Closed')), p
    selected = ['admin-tests.log','admin-server-tests.log','admin-lint.log','admin-gates.json',
                'help-scoped-tests.log','help-scoped-lint.log','help-gates.json',
                'audit-resume-tests.log','audit-resume-lint.log','final-admin-gates.json',
                'upstream-error-tests.log','upstream-error-lint.log','upstream-timeout-resume.log','upstream-error-final.log','upstream-error-final.json',
                'bounded-abort-resume.log','bounded-abort-lint.log','qualified-admin-resume.json',
                'fragmented-body-tests.log','fragmented-upstream-tests.log','fragmented-lint.log','fragmented-gates.json',
                'admin-build-type-failure.log','admin-build-qualified.log','admin-build-fragmented.log',
                'candidate-fragmented-results.json','candidate-fragmented-shutdown.json','candidate-fragmented-gates.json',
                'admin-browser-results.json','admin-browser-shutdown.json','browser-regression.mjs',
                'bounds-cases.mjs','prepare-runners.py','prior-contract-revalidation.mjs',
                'release-notes.py','native-reuse.json','preservation-before.json','i18n-strict.log',
                'asset-preparation-fragmented.json','tsconfig.build.json','local-process-final.json']
    copied = {}
    for name in selected:
        p = RAW / name
        data = p.read_bytes()
        if p.suffix in {'.log','.mjs','.py'}:
            text = '\n'.join(s.rstrip(' \t') for s in data.decode('utf-8-sig').splitlines()).rstrip()
            data = (text + '\n' if text else '').encode()
        (OUT / name).write_bytes(data)
        copied[name] = {'rawSha256':sha(p),'retainedSha256':sha(OUT / name)}
    for p in AUTH.iterdir():
        if p.is_file() and p.suffix in {'.json','.log','.mjs'}:
            text = '\n'.join(s.rstrip(' \t') for s in p.read_text(encoding='utf-8-sig').splitlines()).rstrip()
            data = (text + '\n' if text else '').encode()
            (OUT / ('auth-' + p.name)).write_bytes(data)
    for theme in ['light','dark']:
        shutil.copyfile(RAW / 'browser-fragmented' / ('mode-' + theme + '.png'), OUT / ('mode-' + theme + '.png'))
    write(OUT / 'copy-manifest.json', copied)
    review = {
        'schemaVersion':1, 'assessmentIds':['ASSESS-CAT-001','ASSESS-SEC-001'],
        'status':'reviewed_partial_bound', 'reference':read(OLD / 'contract-review.json')['reference'],
        'priorReview':{'path':rel(OLD / 'contract-review.json'),'sha256':sha(OLD / 'contract-review.json')},
        'contract':{'authorization':'Reject before body read; original route guards run again after replay, retaining account/connection checks.',
                    'commonBytes':16777216,'loginPasswordBytes':8192,'printBytes':16384,
                    'restSampleBytes':4096,'publicationBytes':8192,'readTimeoutMs':30000,
                    'audit':'No tee/clone. Parse at most8KiB after authorization; omit oversized/partial JSON and cap redacted output at8KiB UTF8.',
                    'diagnostic':'At most4096 upstream error bytes, cancel without waiting for EOF; preserve HTTP errors and gateway504/503 versus inbound408.',
                    'memory':'One growable capped buffer; one deadline race for the whole read, no per-frame arrays/listener accumulation.',
                    'cancellation':'Bound actual stream bytes independently of headers; never await hostile cancel promises; handle abort/reader-error ordering.'},
        'verification':{'adminUniqueTests':361,'fullGeneral':356,'newGeneralAfterFullRun':1,'fullExistingServer':2,'newServerCases':2,
                        'finalHelperRechecks':9,'finalTimeoutRecheck':1,'auditRechecks':12,'helpRechecks':17,
                        'productionHttp':57,'requestBoundaryCases':21,'existingSecurityCases':36,
                        'browserCases':11,'browserTargets':'Two isolated Native servers; no new GeoServer process.',
                        'nativeReuseInputs':len(reuse['sourceSampleToolchainInputs']),
                        'nativeReuseArtifacts':len(reuse['artifacts']),'preservedPriorEvidence':reuse['priorEvidenceFilesUnchanged']},
        'findings':['A-CREDENTIAL-INTEGRITY','A-CATALOG-SECURITY-BOUNDARY','A-CATALOG-VISIBILITY-MODES','A-REQUEST-RESOURCE-BOUNDS'],
        'remaining':['A-RESPONSE-RESOURCE-BOUNDS'],
        'limitations':['A-F and whole-product acceptance remain pending; no product completion percentage.',
                       'Node tests have no artificial Debug/Release duplicate; production HTTP/browser gates cover optimized Admin.',
                       'Native source/sample/toolchain inputs and frozen executable/PDB match prior receipts. No Native compile/test rerun; previous GeoServer126 and Native gates reused within that unchanged scope.',
                       'Native restore default remains1MiB. Exact16MiB was accepted by local connection selection, not advertised as Native restore capacity.',
                       'Successful upstream bodies still buffer before target revalidation. This source-reviewed gap is A-RESPONSE-RESOURCE-BOUNDS; no universal output-memory bound is claimed.',
                       'Raw binary uploads keep existing streaming/Native512MiB quota; no new upload quota, aggregate admission-control or system-wide memory SLO claim.',
                       'Strict i18n retains baseline188 missing for most locales,185 English; placeholders0. No new UI strings were introduced.',
                       'Early EPERM, a wrong fixture redirect expectation303/307, audit omission-label defect, TypeScript constraint and abort-order failure remain in raw history. Final failure-free gates are bound separately.',
                       'No PostGIS/IdP/package/install/deployment/QA/commit/tag/version gate was run.']}
    write(OUT / 'contract-review.json', review)
    scope_path = ROOT / 'docs/compatibility/product-scope.json'
    scope = read(scope_path)
    mapping = {'A-CREDENTIAL-INTEGRITY':'credential-revalidation',
               'A-CATALOG-SECURITY-BOUNDARY':'security-revalidation',
               'A-CATALOG-VISIBILITY-MODES':'visibility-revalidation',
               'A-REQUEST-RESOURCE-BOUNDS':'request-bounds'}
    for f in scope['findings']:
        if f['id'] in mapping:
            f['receipt'] = rel(OUT / (mapping[f['id']] + '-receipt.json'))
        if f['id'] == 'A-REQUEST-RESOURCE-BOUNDS':
            f.update(status='implemented-scoped-dev-verified',summary='Bound streamed Admin ingress bytes/time after authorization; single-read bounded audit; production57 and two-target browser11 verified.',
                     requiredGates=['request-boundary-http','stream-cancellation','upstream-error-tests'])
            f['paths'] = list(dict.fromkeys(f['paths'] + ['apps/admin/lib/http/bounded-body.ts','apps/admin/lib/tastegeo/client.ts','apps/admin/tests/bounded-body.test.ts','apps/admin/tests/server/client-body-errors.test.ts']))
    response = {'id':'A-RESPONSE-RESOURCE-BOUNDS','stage':'A','risk':2,'features':['CAT-001','SEC-001','REST-001'],
                'dependsOn':['A-CATALOG-SECURITY-BOUNDARY'],'status':'source-reviewed-gap',
                'summary':'Successful upstream responses are fully arrayBuffer() buffered before target revalidation without a byte ceiling; error diagnostics are now bounded, success/output memory remains unqualified.',
                'paths':['apps/admin/lib/servers/response-version.ts','apps/admin/lib/tastegeo/client.ts'],
                'acceptance':['Define per-response limits and allowed streaming downloads without truncating successful data.','Reject oversized declared/chunked success before exposing body, preserve target revalidation, null/binary/status contracts and cleanup on cancellation.']}
    scope['findings'] = [f for f in scope['findings'] if f['id'] != response['id']] + [response]
    for a in scope['assessments']:
        a.update(path=rel(OUT / 'contract-review.json'),sha256=sha(OUT / 'contract-review.json'),
                 findingIds=review['findings'],remainingFindings=review['remaining'])
    write(scope_path,scope)
    baseline = subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()
    names = subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','apps/admin','Cargo.toml','Cargo.lock','rust-toolchain.toml','packaging/sample-data'],text=True).splitlines()
    inputs = {n:sha(ROOT / n) for n in sorted(set(names)) if (ROOT / n).is_file() and '/.env' not in n}
    standalone = ROOT / 'apps/admin/.runtime/request-resource-bounds-20261030/standalone'
    outputs = {rel(p):sha(p) for p in standalone.rglob('*') if p.is_file() and 'node_modules' not in p.relative_to(standalone).parts}
    outputs.update(reuse['artifacts'])
    runtime_path = ROOT / 'resources/verification/node-security-20261029/node.exe'
    runtime_sha = sha(runtime_path)
    assert runtime_sha == '1c331340fa6cac5e4294725959070a143fa0507195a78ad77eed7943f719aac9'
    outputs[rel(runtime_path)] = runtime_sha
    outputs.update({rel(p):sha(p) for p in OUT.iterdir() if p.is_file() and not p.name.endswith('receipt.json') and p.name not in ['checkpoint.json','final-audit.json']})
    gates = [{'name':n,'exit':0} for n in ['live-http','admin-tests','admin-lint','admin-production-build','request-boundary-http','stream-cancellation','upstream-error-tests','browser','native-debug','native-lint','native-release-build','native-related-release-tests','geoserver-differential']]
    for fid,name in mapping.items():
        write(OUT / (name + '-receipt.json'),{'schemaVersion':1,'findingId':fid,'baseline':baseline,
              'inputs':inputs,'outputs':outputs,'gates':gates,'runtime':'24.22.2','runtimeSha256':runtime_sha,'adminBuildId':browser['adminBuildId'],
              'nativeSha256':browser['nativeSha256'],'scope':review['limitations'],
              'provenance':{'admin':'356+existingServer2+newServer2 unique361 (new fragmentation case qualified after the full run); later changed branches rechecked, not additional unique tests.',
                            'production':'Final46 real Native/Admin+credential6+connection5 and browser11 share the final build.',
                            'native':'Hash-verified unchanged472 inputs and executable/PDB; prior gates and reference126 reused, no Rust rebuild.'}})
    write(OUT / 'checkpoint.json',{'status':'SCOPED_DEV_VERIFIED','findingId':'A-REQUEST-RESOURCE-BOUNDS',
          'baselineCommit':baseline,'version':'0.2.30','adminBuildId':browser['adminBuildId'],
          'wholeProductComplete':False,'allPhaseGates':'pending','next':'A-RESPONSE-RESOURCE-BOUNDS',
          'packageInstallationDeployment':False,'nativeRecompiled':False,'nativeSha256':browser['nativeSha256']})


if __name__ == '__main__':
    main()
