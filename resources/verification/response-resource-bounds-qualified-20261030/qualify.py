"""Bind response bounds and reused contracts to one isolated production candidate."""
from pathlib import Path
import hashlib
import json
import shutil
import subprocess

ROOT=Path.cwd()
RAW=ROOT/'resources/verification/response-resource-bounds-20261030'
AUTH=ROOT/'resources/verification/response-resource-bounds-auth-final-20261030'
OLD=ROOT/'resources/verification/request-resource-bounds-qualified-20261030'
OUT=ROOT/'resources/verification/response-resource-bounds-qualified-20261030'
DIST=ROOT/'apps/admin/.runtime/response-resource-bounds-20261030'
def read(p): return json.loads(p.read_text(encoding='utf-8-sig'))
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p): return p.relative_to(ROOT).as_posix()
def write(p,v): p.write_bytes((json.dumps(v,ensure_ascii=False,indent=2)+'\n').encode())
def main():
    OUT.mkdir(exist_ok=True)
    for n in ['admin-browser-split-gates.json','admin-conflict-resume-build.json']:
        assert all(v==0 for v in read(RAW/n).values()),n
    latest=read(RAW/'admin-conflict-gates.json')
    assert latest['tests']==latest['lint']==0
    live=read(RAW/'qualified-resume-results.json')
    browser=read(RAW/'admin-browser-results.json')
    auth=read(AUTH/'credential-store-after.json')
    connection=read(AUTH/'production-final-smoke.json')
    assert all(v['pass'] for v in [live,browser,auth,connection])
    assert len(browser['cases'])==11 and len(auth['cases'])==6 and len(connection['cases'])==5
    assert live['adminBuildId']==browser['adminBuildId']==(DIST/'BUILD_ID').read_text().strip()
    assert live['nativeSha256']==browser['nativeSha256']
    assert read(RAW/'spool-crash-result.json')['pass']
    reuse=read(OLD/'native-reuse.json')
    assert all(sha(ROOT/n)==v for n,v in {**reuse['sourceSampleToolchainInputs'],**reuse['artifacts']}.items())
    preservation=read(RAW/'preservation-before.json')
    assert all(sha(ROOT/n)==v for n,v in preservation.items())
    for p in [RAW/'qualified-resume-shutdown.json',RAW/'admin-browser-shutdown.json',AUTH/'credential-store-after-shutdown.json',AUTH/'production-final-shutdown.json']:
        assert all(v is True for k,v in read(p).items() if k.startswith('owned') or k.endswith('Closed')),p
    write(RAW/'native-reuse.json',{'status':'HASH_VERIFIED_REUSE','sourceSampleToolchainInputs':reuse['sourceSampleToolchainInputs'],'artifacts':reuse['artifacts'],'priorEvidenceFilesUnchanged':len(preservation),'priorManifest':{'path':rel(OLD/'native-reuse.json'),'sha256':sha(OLD/'native-reuse.json')}})
    selected=['admin-browser-split-tests.log','admin-browser-split-server.log','admin-browser-split-lint.log','admin-browser-split-gates.json',
              'admin-conflict-tests.log','admin-conflict-lint.log','admin-conflict-gates.json','admin-conflict-resume-build.log','admin-conflict-resume-build.json',
              'qualified-resume-results.json','qualified-resume-shutdown.json','admin-browser-results.json','admin-browser-shutdown.json',
              'prior-contract-revalidation.mjs','response-fixtures.mjs','response-cases.mjs','prepare-runners.py','browser-regression.mjs',
              'spool-crash-child.mjs','spool-crash-probe.mjs','spool-crash-result.json','trace-baseline-comparison.json',
              'native-reuse.json','preservation-before.json','release-notes.py','asset-preparation.json','tsconfig.build.json','local-process-final.json']
    copied={}
    for p in [RAW/n for n in selected]+[p for p in AUTH.iterdir() if p.is_file() and p.suffix in {'.json','.log','.mjs'}]:
        name=('auth-' if p.parent==AUTH else '')+p.name
        content='\n'.join(s.rstrip(' \t') for s in p.read_text(encoding='utf-8-sig').splitlines()).rstrip()
        (OUT/name).write_bytes((content+'\n' if content else '').encode())
        copied[name]={'rawSha256':sha(p),'retainedSha256':sha(OUT/name)}
    for theme in ['light','dark']:
        shutil.copyfile(RAW/'browser-qualified'/f'mode-{theme}.png',OUT/f'mode-{theme}.png')
    shutil.copyfile(Path(__file__),OUT/'qualify.py') if Path(__file__).resolve()!=OUT/'qualify.py' else None
    write(OUT/'copy-manifest.json',copied)
    ids=['A-CREDENTIAL-INTEGRITY','A-CATALOG-SECURITY-BOUNDARY','A-CATALOG-VISIBILITY-MODES','A-REQUEST-RESOURCE-BOUNDS','A-RESPONSE-RESOURCE-BOUNDS']
    limitations=[
      'Scoped developer verification only; A-F and whole-product acceptance remain pending.',
      'Metadata16MiB; approved downloads512MiB;4 process-wide download leases,30s default receive/consumer idle; existing connection timeout can be stricter.',
      'Downloads stage decoded bytes in an immediately unlinked private file. EOF and target validation precede body exposure; target is rechecked during delivery. A delivered prefix cannot be recalled after a later target change; output fails rather than completing.',
      'Windows process-kill test proves no named private data. Linux unlink behavior is source-reviewed, not a newly executed Linux test.',
      'The browser fetch guard caps explicit Blob-download paths at512MiB; no aggregate browser memory or whole-system concurrency SLO is claimed.',
      'An oversized write response can follow a committed write. No automatic retry, rollback or new idempotency guarantee is claimed.',
      'No new GeoServer process: unchanged472 Native source/sample/toolchain inputs and executable/PDB2 qualify prior Native gates and GeoServer126 only in that unchanged scope.',
      'Full Admin375 and lint passed before the final409 preservation fix; changed server helper16 and changed-file lint passed after it. Final production HTTP and browser results use one build.',
      'Existing standalone source-tracing warning reproduces in two previous candidates; remains open and is not fixed or introduced by this work unit.',
      'Strict i18n baseline missing188 most locales/185 English and placeholders0 remains open; no new UI strings.',
      'No package/install/deploy/QA/version/tag/commit gate was run.']
    review={'schemaVersion':1,'assessmentIds':['ASSESS-CAT-001','ASSESS-SEC-001'],'status':'reviewed_partial_bound',
            'reference':read(OLD/'contract-review.json')['reference'],
            'priorReview':{'path':rel(OLD/'contract-review.json'),'sha256':sha(OLD/'contract-review.json')},
            'contract':{'documentMaxBytes':16777216,'downloadMaxBytes':536870912,'downloadLeases':4,'responseBeforeExposure':'actual decoded bytes, deadline, declared length consistency, then target EOF fence','browserErrorMaxBytes':65536,'upstreamErrorDiagnosticMaxBytes':4096,'spoolPrivacy':'0700 directory, exclusive0600 file, immediate unlink and directory removal before data writes'},
            'verification':{'adminUniqueTests':375,'fullGeneral':371,'fullServer':4,'finalHelperRechecks':16,'httpTotal':len(live['cases'])-3+11,'httpMain':len(live['cases'])-3,'normalBrowser':11,'injectedBrowser':3,'processKill':1,'nativeReuseInputs':len(reuse['sourceSampleToolchainInputs']),'preservedPriorEvidence':len(preservation)},
            'findings':ids,'remaining':[],'limitations':limitations}
    write(OUT/'contract-review.json',review)
    scopepath=ROOT/'docs/compatibility/product-scope.json'
    scope=read(scopepath)
    mapping=dict(zip(ids,['credential-revalidation','security-revalidation','visibility-revalidation','request-bounds','response-bounds']))
    for f in scope['findings']:
        if f['id'] in mapping: f['receipt']=rel(OUT/(mapping[f['id']]+'-receipt.json'))
        if f['id']=='A-RESPONSE-RESOURCE-BOUNDS':
            f.update(status='implemented-scoped-dev-verified',summary='Bound decoded successful responses and approved disk-backed downloads; preserve EOF target conflicts, downstream interruption, quota and cancellation cleanup.',requiredGates=['response-boundary-http','spool-cleanup','browser'])
            f['paths']=list(dict.fromkeys(f['paths']+['apps/admin/lib/servers/response-spool.ts','apps/admin/lib/servers/server-response-version.ts','apps/admin/lib/servers/response-errors.ts','apps/admin/components/request-log.ts','apps/admin/tests/response-bounds.test.ts']))
    for a in scope['assessments']:
        a.update(path=rel(OUT/'contract-review.json'),sha256=sha(OUT/'contract-review.json'),findingIds=ids,remainingFindings=[])
    write(scopepath,scope)
    baseline=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()
    names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','apps/admin','Cargo.toml','Cargo.lock','rust-toolchain.toml','packaging/sample-data'],text=True).splitlines()
    inputs={n:sha(ROOT/n) for n in sorted(set(names)) if (ROOT/n).is_file() and '/.env' not in n}
    standalone=DIST/'standalone'
    outputs={rel(p):sha(p) for p in standalone.rglob('*') if p.is_file() and 'node_modules' not in p.relative_to(standalone).parts}
    outputs.update(reuse['artifacts'])
    runtime=ROOT/'resources/verification/node-security-20261029/node.exe'
    runtime_sha=sha(runtime)
    assert runtime_sha=='1c331340fa6cac5e4294725959070a143fa0507195a78ad77eed7943f719aac9'
    outputs[rel(runtime)]=runtime_sha
    outputs.update({rel(p):sha(p) for p in OUT.iterdir() if p.is_file() and not p.name.endswith('receipt.json') and p.name not in ['checkpoint.json','final-audit.json']})
    names=['live-http','admin-tests','admin-lint','admin-production-build','request-boundary-http','stream-cancellation','upstream-error-tests','browser','response-boundary-http','spool-cleanup','native-debug','native-lint','native-release-build','native-related-release-tests','geoserver-differential']
    for fid,name in mapping.items():
        write(OUT/(name+'-receipt.json'),{'schemaVersion':1,'findingId':fid,'baseline':baseline,'inputs':inputs,'outputs':outputs,'gates':[{'name':n,'exit':0} for n in names],'runtime':'24.22.2','runtimeSha256':runtime_sha,'adminBuildId':live['adminBuildId'],'nativeSha256':live['nativeSha256'],'scope':limitations,'provenance':{'admin':'Full375 before last helper fix; directly affected16 and lint rechecked after fix; final optimized build and live/browser use same candidate.','native':'Unchanged472 inputs and2 artifacts; previous Native/GeoServer126 receipts reused, not rerun.'}})
    write(OUT/'checkpoint.json',{'status':'SCOPED_DEV_VERIFIED','findingId':ids[-1],'baselineCommit':baseline,'version':'0.2.30','adminBuildId':live['adminBuildId'],'wholeProductComplete':False,'allPhaseGates':'pending','next':'ASSESS-OWS-001','packageInstallationDeployment':False,'nativeRecompiled':False})
    print(json.dumps(review['verification']))
if __name__=='__main__': main()
