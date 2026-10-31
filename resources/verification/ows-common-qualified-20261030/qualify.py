"""Qualify a bounded OWS work unit; preserve open protocol gaps and old evidence."""
from pathlib import Path
import hashlib,json,re,shutil,subprocess,zipfile
ROOT=Path.cwd();RAW=ROOT/'resources/verification/ows-common-20261030'
OUT=ROOT/'resources/verification/ows-common-qualified-20261030'
OLD=ROOT/'resources/verification/response-resource-bounds-qualified-20261030'
def read(p):return json.loads(p.read_text(encoding='utf-8-sig'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(ROOT).as_posix()
def write(p,v):p.write_bytes((json.dumps(v,ensure_ascii=False,indent=2)+'\n').encode())
def main():
    OUT.mkdir(exist_ok=True)
    gates=read(RAW/'service-rust-gates.json');assert all(v==0 for v in gates.values())
    assert all(v==0 for v in read(RAW/'auth-order-gates.json').values())
    assert read(RAW/'fmt-service-changed.json')['changedFilesFormat']==0
    assert read(RAW/'fmt-auth-server.json')['serverFormat']==0
    before=read(RAW/'before-results.json');after=read(RAW/'after-auth-final-results.json')
    assert len(before['cases'])==len(after['cases'])==60 and len(after['extra'])==7
    oldcases={c['case']:c for c in before['cases']}
    fixed=[c['case'] for c in after['cases'] if c['equal'] and not oldcases[c['case']]['equal']]
    regressions=[c['case'] for c in after['cases'] if not c['equal'] and oldcases[c['case']]['equal']]
    assert not regressions and len(fixed)==17 and after['equal']==40
    pending=[c for c in after['cases'] if not c['equal']]
    matrix=read(RAW/'final-matrix-results.json');assert matrix['pass'] and len(matrix['cases'])==126 and len(matrix['extra'])==6
    live=read(RAW/'qualified-final-results.json');browser=read(RAW/'admin-browser-results.json')
    assert live['pass'] and len(live['cases'])==66 and browser['pass'] and len(browser['cases'])==11
    artifact=read(RAW/'native-artifact.json')['artifacts'];binary=next(v for n,v in artifact.items() if n.endswith('.exe'))
    assert after['exeSha256']==matrix['binarySha256']==live['nativeSha256']==browser['nativeSha256']==binary
    assert live['adminBuildId']==browser['adminBuildId']==read(OLD/'checkpoint.json')['adminBuildId']
    admin=read(RAW/'admin-reuse.json')
    assert all(sha(ROOT/n)==v for n,v in {**admin['inputs'],**admin['artifacts'],**artifact}.items())
    previous_native={n:v for n,v in read(OLD/'response-bounds-receipt.json')['outputs'].items() if n.startswith('artifacts/')}
    assert all(sha(ROOT/n)==v for n,v in previous_native.items())
    assert read(RAW/'local-process-final.json')['ownedNamedProcessesRemaining']==0
    for name in ['after-auth-final-shutdown.json','final-matrix-shutdown.json','qualified-final-shutdown.json','admin-browser-shutdown.json','shutdown.json']:
        assert all(v is True for k,v in read(RAW/name).items() if k.startswith('owned') or k.endswith('Closed')),name
    preserved=read(RAW/'preservation-before.json')
    assert sha(ROOT/'crates/tastegeo-server/src/catalog_visibility.rs')==preserved['crates/tastegeo-server/src/catalog_visibility.rs']
    prior=[n for n in preserved if n.startswith('resources/verification/')]
    assert all(sha(ROOT/n)==preserved[n] for n in prior)
    # Keep only protocol captures and root-level safe records, never runtime dirs.
    selected=['environment.json','source-binding.json','reference-results.json','reference-responses.zip','reference.py','shutdown.json',
      'before-results.json','before-shutdown.json','after-auth-final-results.json','after-auth-final-shutdown.json','capture-native.py',
      'after-service-final-console.log','stage2-native-artifact.json','reference-console.log',
      'debug-service-workspace.log','clippy-service.log','release-service-build.log','common-service-release.log','server-service-release.log','service-rust-gates.json',
      'debug-auth-server.log','clippy-auth-server.log','release-auth-build.log','release-auth-server.log','auth-order-gates.json',
      'fmt.log','fmt-service-changed.log','fmt-service-changed.json','fmt-auth-server.log','fmt-auth-server.json','reproduce.log','admin-reuse.json','native-artifact.json',
      'final-matrix-results.json','final-matrix-shutdown.json','native-matrix.mjs','reference-normalized.json',
      'qualified-final-results.json','qualified-final-shutdown.json','prior-contract-revalidation.mjs',
      'admin-browser-results.json','admin-browser-shutdown.json','browser-regression.mjs','preservation-before.json','local-process-final.json',
      'prepare-revalidation.py','release-notes.py','release-wcs-notes.py']
    selected += [p.name for p in RAW.glob('pinned-*.java')]
    copies={}
    for name in selected:
        p=RAW/name;data=p.read_bytes()
        if p.suffix!='.zip':
            text='\n'.join(s.rstrip(' \t') for s in data.decode('utf-8-sig').splitlines()).rstrip();data=(text+'\n' if text else '').encode()
        (OUT/name).write_bytes(data);copies[name]={'rawSha256':sha(p),'retainedSha256':sha(OUT/name)}
    with zipfile.ZipFile(OUT/'native-responses.zip','w',zipfile.ZIP_DEFLATED) as z:
        for p in (RAW/'after-auth-final/responses').glob('*.bin'):z.write(p,p.name)
    for theme in ['light','dark']:shutil.copyfile(RAW/'browser-final'/f'mode-{theme}.png',OUT/f'mode-{theme}.png')
    if Path(__file__).resolve()!=OUT/'qualify.py':shutil.copyfile(Path(__file__),OUT/'qualify.py')
    write(OUT/'copy-manifest.json',copies)
    debug=(RAW/'debug-service-workspace.log').read_text(encoding='utf-8-sig')
    counts=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',debug)
    verification={'debugPassed':sum(int(a) for a,b,c in counts),'debugIgnored':sum(int(c) for a,b,c in counts),'newDebugAfterFull':1,'debugServerRechecks':sum(int(a) for a,b,c in re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',(RAW/'debug-auth-server.log').read_text(encoding='utf-8-sig'))),'relatedReleaseCommon':15,'relatedReleaseServer':2,
      'referenceConditions':60,'beforeEqual':23,'afterEqual':40,'fixed':17,'remaining':20,'extraChecks':7,'extraHttp':6,
      'visibilityDifferential':126,'visibilityLifecycle':6,'httpFresh':63,'httpAdminOnlyReused':11,'normalBrowser':11,'injectedBrowser':3,
      'adminUniqueTestsReused':375,'lastAdminHelperRechecksReused':16,'preservedPriorEvidenceFiles':len(prior)}
    limitations=['OWS-001 remains partial:20 measured version/exception differences, unmeasured XML/query+body precedence, malformed escapes and other protocol versions remain unqualified.',
      'Decisions compare HTTP status, normalized Content-Type, root namespace/name/version and exception code/locator. No full capabilities resource/operation, RGB, raster value, performance or conformance claim.',
      'Pinned2.27.1/c7e6e87 git blobs and fresh2.27.1 runtime govern. The source checkout HEAD differs and is not substituted for the pin.',
      'Debug workspace and Clippy/workspace Release build are current; common15/server2 Release tests directly cover changed boundaries; after full workspace1134 the final server authorization-order correction was rechecked with all server Debug tests, Clippy, Release build and2 Release tests; other crates have no dependency on tastegeo-server.28 ignored external-condition tests are not passes.',
      'Whole-workspace rustfmt fails on the byte-identical pre-existing catalog_visibility.rs. Both changed files pass scoped rustfmt; no unrelated formatting rewrite.',
      'Admin compile/test/runtime inputs and standalone artifacts hash-match the previous candidate, so375 plus last16/lint/build and11 pure-Admin HTTP checks are reused. New Native HTTP63 and browser14 are freshly run.',
      'Older Native/GeoServer renderer251, style48 and other historical suites are preserved; they are not promoted into a new whole-candidate acceptance.',
      'Missing .env is recorded. This unit uses explicit isolated runtime/sample/localhost parameters; no configured production endpoint or PostGIS was contacted.',
      'Existing strict i18n188/185 and standalone trace warning remain open; no UI strings/layout changed.',
      'No package/install/deploy/QA/version/tag/commit; A-F and whole-product acceptance remain pending.']
    review={'schemaVersion':1,'assessmentId':'ASSESS-OWS-001','status':'reviewed_partial_bound',
      'reference':read(OLD/'contract-review.json')['reference'],'sourceBindingSha256':sha(OUT/'source-binding.json'),
      'contracts':[
        {'id':'OWS-KVP-NAMES','java':'KvpUtils.normalize/getSingleValue','rust':'KvpParameters::parse','api':'GET/form service endpoints','status':'partial; key case/decoding/singletons exist; malformed escapes and all repeated vendor fields unqualified'},
        {'id':'OWS-DISPATCH-NORMALIZATION','java':'Dispatcher.normalize','rust':'RequestContext::from_query_with_service_hint','api':'WMS/WFS/WCS plus WMTS service/version','status':'implemented-scoped-dev-verified','cases':fixed},
        {'id':'OWS-WCS20-SERVICE','java':'wcs2_0.util.RequestUtils.checkService','rust':'wcs_20_service_parameter_exception + OgcException::to_ows_20_xml','api':'WCS2.0.1 SERVICE blank/empty/case','status':'implemented-scoped-dev-verified'},
        {'id':'OWS-VERSION-PRECEDENCE','java':'Dispatcher.parseKVP + RequestUtils.getVersionPreOws/getVersionOws','rust':'Version::from_str and service-specific negotiate functions','status':'confirmed-gap','cases':[c['case'] for c in pending if any(x in c['case'] for x in ['version','accept'])]},
        {'id':'OWS-EXCEPTION-ADAPTER','java':'Dispatcher and service-specific exception handlers','rust':'dispatch_ows/ows_exception_response','status':'confirmed-gap','cases':[c['case'] for c in pending if not any(x in c['case'] for x in ['version','accept'])]},
        {'id':'OWS-TRANSPORT-AND-CAPABILITIES','java':'Dispatcher KVP/form/XML + service capabilities serializers','rust':'dispatch_ows + WMS/WFS/WCS/WMTS handlers','admin':'Existing bound map/REST proxy, unchanged','status':'partial; GET/form and root/version observed, full XML merge and capabilities content/conformance remain pending'},
        {'id':'OWS-AUTHORIZATION','java':'security filters + dispatch service validation','rust':'authentication and policy approval, then WCS check; normalized operation_action','status':'scoped-dev-verified','checks':after['extra']}],
      'verification':verification,'findingIds':['A-OWS-KVP-NORMALIZATION','A-OWS-SERVICE-VALIDATION'],
      'remainingFindings':['A-OWS-VERSION-NEGOTIATION','A-OWS-EXCEPTION-CONTRACT'],'limitations':limitations}
    write(OUT/'contract-review.json',review)
    write(OUT/'differences.json',{'fixed':fixed,'regressions':regressions,'remaining':pending,'comparison':'Exact normalized decisions; no tolerances widened'})
    scopepath=ROOT/'docs/compatibility/product-scope.json';scope=read(scopepath)
    mapping={'A-CREDENTIAL-INTEGRITY':'credential-revalidation','A-CATALOG-SECURITY-BOUNDARY':'security-revalidation','A-CATALOG-VISIBILITY-MODES':'visibility-revalidation','A-REQUEST-RESOURCE-BOUNDS':'request-bounds','A-RESPONSE-RESOURCE-BOUNDS':'response-bounds','A-OWS-KVP-NORMALIZATION':'ows-normalization','A-OWS-SERVICE-VALIDATION':'ows-service'}
    for f in scope['findings']:
        if f['id'] in mapping:f['receipt']=rel(OUT/(mapping[f['id']]+'-receipt.json'))
    additions=[
      {'id':'A-OWS-KVP-NORMALIZATION','risk':2,'status':'implemented-scoped-dev-verified','summary':'Normalize common service/request/version spaces with Java trim semantics, preserve resource text, reject duplicates before normalization, retain WMTS operation whitespace semantics.','requiredGates':['ows-differential','native-related-release-tests','native-format-changed'],'acceptance':['Match all measured whitespace decisions without trimming resource names or changing duplicate detection.','Preserve pre-existing successful protocol controls and reject normalized writes for read-only users.']},
      {'id':'A-OWS-SERVICE-VALIDATION','risk':2,'status':'implemented-scoped-dev-verified','summary':'Reject empty/blank/lowercase WCS2 SERVICE after policy approval using the measured OWS2 namespace/version/locator contract.','requiredGates':['ows-differential','ows-auth-http','native-related-release-tests'],'acceptance':['Match WCS2.0.1 empty/blank/lowercase SERVICE error HTTP/namespace/version/locator.','Maintain401/403 before service diagnostics and preserve the legacy WCS path.']},
      {'id':'A-OWS-VERSION-NEGOTIATION','risk':2,'status':'source-reviewed-gap','summary':'9 measured short-version/AcceptVersions/WMTS negotiation differences; preserve protocol-specific precedence and error outcomes.', 'acceptance':['Match every version/accept decision in differences.json, VERSION/ACCEPTVERSIONS/WMTVER precedence and disabled/supported versions against pinned reference.','Preserve existing successful60 control corpus, authorization and request limits.']},
      {'id':'A-OWS-EXCEPTION-CONTRACT','risk':3,'status':'source-reviewed-gap','summary':'11 measured missing/unknown/duplicate parameter error envelope, HTTP, Content-Type, locator and WMTS report-version differences.', 'acceptance':['Match every exception decision in differences.json without broadening successful data access.','Exercise parse/dispatch/service phases separately for each supported protocol version.']}]
    for f in additions:
        f.update(stage='A',features=['OWS-001'],dependsOn=['A-CATALOG-SECURITY-BOUNDARY'],paths=['crates/tastegeo-ogc-common/src/lib.rs','crates/tastegeo-server/src/lib.rs'])
        if f['id'] in mapping:f['receipt']=rel(OUT/(mapping[f['id']]+'-receipt.json'))
    scope['findings']=[f for f in scope['findings'] if f['id'] not in {a['id'] for a in additions}]+additions
    oldreviews={}
    for a in scope['assessments']:
        if a['id']!='ASSESS-OWS-001':
            original=OLD/'contract-review.json';value=read(original)
            name=a['id'].lower()+'-review.json';write(OUT/name,{'schemaVersion':1,'assessmentId':a['id'],'status':'reviewed_partial_bound','reference':value['reference'],'historicalReview':{'path':rel(original),'sha256':sha(original)},'findingIds':a['findingIds'],'remainingFindings':a['remainingFindings'],'currentBinding':{'nativeSha256':binary,'adminBuildId':live['adminBuildId'],'revalidation':'Current Native visibility126/lifecycle6, HTTP63 and browser14; unchanged Admin gates and auth11 reuse, format baseline recorded in OWS review'},'verification':verification,'limitations':limitations})
            a.update(path=rel(OUT/name),sha256=sha(OUT/name))
            oldreviews[a['id']]=name
    scope['assessments']=[a for a in scope['assessments'] if a['id']!='ASSESS-OWS-001']+[{'id':'ASSESS-OWS-001','path':rel(OUT/'contract-review.json'),'sha256':sha(OUT/'contract-review.json'),'findingIds':review['findingIds'],'remainingFindings':review['remainingFindings']}]
    write(scopepath,scope)
    baseline=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()
    names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','apps/admin','Cargo.toml','Cargo.lock','rust-toolchain.toml','packaging/sample-data'],text=True).splitlines()
    inputs={n:sha(ROOT/n) for n in sorted(set(names)) if (ROOT/n).is_file() and '/.env' not in n}
    outputs={**admin['artifacts'],**artifact}
    outputs.update({rel(p):sha(p) for p in OUT.iterdir() if p.is_file() and not p.name.endswith('receipt.json') and p.name not in ['checkpoint.json','final-audit.json']})
    names=['live-http','admin-tests','admin-lint','admin-production-build','request-boundary-http','stream-cancellation','upstream-error-tests','browser','response-boundary-http','spool-cleanup','native-debug','native-lint','native-release-build','native-related-release-tests','geoserver-differential','ows-differential','ows-auth-http','native-format-changed']
    for fid,name in mapping.items():
        write(OUT/(name+'-receipt.json'),{'schemaVersion':1,'findingId':fid,'baseline':baseline,'inputs':inputs,'outputs':outputs,'gates':[{'name':n,'exit':0} for n in names]+[{'name':'native-format-workspace','exit':1,'reason':'Unchanged pre-existing catalog_visibility.rs formatting'}],'nativeSha256':binary,'adminBuildId':live['adminBuildId'],'runtime':'24.22.2','runtimeSha256':sha(ROOT/'resources/verification/node-security-20261029/node.exe'),'scope':limitations,'provenance':verification})
    write(OUT/'checkpoint.json',{'status':'SCOPED_DEV_VERIFIED_WITH_BASELINE_FORMAT_FAILURE','baselineCommit':baseline,'version':'0.2.30','nativeSha256':binary,'adminBuildId':live['adminBuildId'],'assessmentId':'ASSESS-OWS-001','next':'A-OWS-VERSION-NEGOTIATION','remainingMeasuredDifferences':20,'wholeProductComplete':False,'allPhaseGates':'pending','packageInstallationDeployment':False})
    print(json.dumps(verification))
if __name__=='__main__':main()
