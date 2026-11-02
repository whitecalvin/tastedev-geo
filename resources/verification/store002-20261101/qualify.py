"""Bind the bounded local-vector fix, preserving historical candidate evidence."""
from pathlib import Path
import collections, hashlib, json, subprocess, zipfile

R = Path.cwd()
E = Path(__file__).resolve().parent
read = lambda p: json.loads(p.read_text(encoding='utf-8'))
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
rel = lambda p: p.relative_to(R).as_posix()
def save(p, value):
    p.write_text(json.dumps(value, ensure_ascii=False, indent=2)+'\n', encoding='utf-8', newline='\n')

a = read(E/'artifact.json')
assert sha(R/a['path']) == a['sha256']
assert all(sha(R/n) == h for n,h in a['source'].items())
assert read(E/'primary-key-results.json')['pass']
assert read(E/'native-fixed-shutdown.json')['ownedNativeExited']
assert read(E/'reference-current-shutdown.json')['ownedReferenceExited']
reuse = read(E/'preservation-reuse.json')
for group in ['adminInputs', 'adminOutputs', 'historicalCanonicalFiles']:
    for n,h in reuse[group].items():
        assert sha(R/n) == h, n
previous_tool = reuse['roadmapToolTests']
Q = R/'resources/verification/reference3-cog-current-20261101'
component = read(Q/'component-gate-reuse.json')
tool_inputs = read(Q/'candidate-inputs.json')['toolInputs']
tool = {'passed':component['toolTests'],
    'inputs':{n:h for n,h in tool_inputs.items() if n in ['tools/product_roadmap.py','tools/test_product_roadmap.py']},
    'log':component['toolLog'],'sha256':component['toolLogSha256'],
    'supersededInheritedRecord':previous_tool,
    'scope':'Use actual latest21-test binding; inherited20-test snapshot is stale and not reused.'}
assert len(tool['inputs']) == 2
assert all(sha(R/n) == h for n,h in tool['inputs'].items())
assert sha(R/tool['log']) == tool['sha256']
reuse['roadmapToolTests'] = tool
reuse['previousReleaseNotesSha256'] = reuse.pop('releaseNotesUnchangedSha256')
reuse['currentReleaseNotesSha256'] = sha(R/'docs/releases/next.md')
reuse['releaseNotesReason'] = 'Authorized GeoPackage primary-key visibility fix, all25 supported-language sections; old note bytes remain in historical receipts.'
save(E/'preservation-reuse.json', reuse)

# Keep the old Native audit immutable; recheck the same oracle for the new build.
binding = read(E/'input-audit.json')
B = R/'resources/verification/reference3-runtime-20261030'
for n,h in binding['libraries'].items(): assert sha(B/'runtime'/n) == h, n
for n,h in binding['launcherInputs'].items(): assert sha(Path(n)) == h, n
assert sha(B/'launcher/ReferenceServer.class') == binding['launcherClassSha256']
source_root = Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver')
assert sha(source_root/'src/web/app/target/geoserver.war') == binding['warSha256']
binding.update(nativeSha256=a['sha256'], nativeCompiledInputsUnchanged=True,
    newBuild=True, previousAuditSha256=sha(E/'input-audit.json'), rebuild=True,
    boundary='Same pinned oracle bytes; new development Native built from artifact.json source map. No old whole-candidate runtime result is promoted.')
save(E/'current-reference-binding.json', binding)

cases = []
for row in read(E/'after-results.json')['cases']:
    native, reference = (row['products'][p] for p in ['native','reference'])
    actual = all(p.get('type') == 'FeatureCollection' and isinstance(p.get('features'), list) for p in [native, reference])
    category = 'exact-features' if actual and row['equal'] else 'unsupported-sort' if row['mode'] == 'sort' else 'unexpected'
    if actual and not row['equal'] and row['mode'] != 'sort':
        nf, rf = native['features'], reference['features']
        assert len(nf) == len(rf)
        errors = []
        def coords(x, y):
            if isinstance(x, list):
                assert isinstance(y,list) and len(x)==len(y)
                for v,w in zip(x,y): coords(v,w)
            else: errors.append(abs(x-y))
        for x,y in zip(nf,rf):
            assert x['id']==y['id'] and x['properties']==y['properties']
            assert x['geometry']['type']==y['geometry']['type']
            coords(x['geometry']['coordinates'],y['geometry']['coordinates'])
        assert max(errors)<=1e-7
        category='coordinate-precision-within-1e-7'
    assert category != 'unexpected', row['layer']
    cases.append({k:row[k] for k in ['layer','version','mode']} | {'classification':category,'bothFeatureCollections':actual})
counts = dict(collections.Counter(x['classification'] for x in cases))
assert counts=={'exact-features':12,'unsupported-sort':9,'coordinate-precision-within-1e-7':6},counts
save(E/'after-classification.json', {'cases':cases,'counts':counts,'scope':'Semantic features only; HTTP200 legacy XML exceptions are not successful queries. Coordinate tolerance is diagnostic, not an exact-parity pass.'})
contract=read(E/'contract-map.json')
for c in contract['contracts']:
    if c['id']=='LOCAL-PK-VISIBILITY': c['status']='scoped-dev-verified-current-candidate'
save(E/'contract-map.json',contract)

scope=read(R/'docs/compatibility/product-scope.json')
reference={k:scope['reference'][k] for k in ['version','commit']} | {'binding':rel(E/'current-reference-binding.json'),'bindingSha256':sha(E/'current-reference-binding.json'),'runtimeRevision':binding['runtimeRevision']}
finding={'id':'A-FILE-PRIMARY-KEY-VISIBILITY','stage':'A','risk':1,'features':['STORE-002','CAT-001','REST-001'],'dependsOn':[],
    'status':'implemented-scoped','summary':'Honor GeoPackage primary-key visibility in imported catalog, REST configuration, public schema and WFS output without changing feature IDs.',
    'paths':['crates/tastegeo-catalog/src/lib.rs','crates/tastegeo-store-geopackage/src/lib.rs','crates/tastegeo-rest-api/src/lib.rs','crates/tastegeo-server/src/lib.rs'],
    'acceptance':['Default and explicit false omit ordinary primary-key attributes; explicit true exposes them, preserving ResourceId/FID.', 'Persist explicit changes through restart; reject invalid booleans and reader updates without changing state; preserve source file bytes.'],
    'requiredGates':['native-debug','native-release-tests','native-clippy','native-release-build','local-primary-key-live'],
    'receipt':rel(E/'a-file-primary-key-visibility-receipt.json'),
    'qualificationScope':'Native07848394 local GeoPackage setting, schema8, FID pairs12, denied/invalid4 phases and restart; no general sort/write/UI parity.'}
assert not any(f['id']==finding['id'] for f in scope['findings'])
scope['findings'].append(finding)
remaining=[
 ('A-LOCAL-VECTOR-SOURCE-LIFECYCLE','A',1,'Detect file/sidecar replacement, stale schema/index and cancellation without mixed-source query results.', ['crates/tastegeo-store-shapefile/src/lib.rs','crates/tastegeo-store-geopackage/src/lib.rs'], ['Replace source and sidecars between schema and read; verify fail-closed/reopen behavior, cancellation and bounded work.']),
 ('B-LOCAL-VECTOR-QUERY-PROFILES','B',2,'Resolve observed unsupported sort9 and query/filter/paging/projection behavior against pinned3.x.', ['crates/tastegeo-store-shapefile/src/lib.rs','crates/tastegeo-store-geopackage/src/lib.rs'], ['Compare actual FeatureCollection results for sorting/filtering/paging/FID and failures across all WFS versions.']),
 ('B-LOCAL-VECTOR-TYPES-ENCODINGS','B',3,'Qualify DBF/SQLite types, nulls, encodings, geometry/CRS and observed six road-coordinate precision differences.', ['crates/tastegeo-store-shapefile/src/lib.rs','crates/tastegeo-store-geopackage/src/lib.rs'], ['Use immutable edge fixtures and compare schema/JSON/GML values and coordinate serialization without claiming diagnostic tolerance is parity.']),
 ('C-LOCAL-VECTOR-WRITE-PROFILES','C',1,'Implement currently read-only local vector writes with transaction/lock/recovery safety.', ['crates/tastegeo-store-shapefile/src/lib.rs','crates/tastegeo-store-geopackage/src/lib.rs'], ['Test write/lock/rollback/concurrency/account isolation and process interruption on owned writable copies.']),
 ('C-LOCAL-VECTOR-ADMIN-WORKFLOW','C',2,'Complete register/publish/preview/edit/delete local vector workflow and primary-key setting administration.', ['apps/admin','crates/tastegeo-server/src/lib.rs'], ['Exercise two browsers, accounts, connections, expiration, conflicts and recoverable drafts against real servers.']),
 ('D-LOCAL-VECTOR-BUNDLE-RECOVERY','D',1,'Bind local file bundles and catalog generations for consistent restore and safe restart.', ['crates/tastegeo-server/src/recovery_catalog.rs','crates/tastegeo-store-geopackage/src/lib.rs'], ['Reject mixed database/sidecar/catalog restore; verify interrupted restore and old-key fences before explicit resume.'])]
for fid,stage,risk,summary,paths,acceptance in remaining:
    assert not any(f['id']==fid for f in scope['findings'])
    scope['findings'].append({'id':fid,'stage':stage,'risk':risk,'features':['STORE-002'],'dependsOn':['A-FILE-PRIMARY-KEY-VISIBILITY'],'status':'needs-analysis','summary':summary,'paths':paths,'acceptance':acceptance})
review={'schemaVersion':1,'assessmentId':'ASSESS-STORE-002','status':'reviewed_partial_bound','reference':reference,'findingIds':[finding['id']],
 'remainingFindings':[x[0] for x in remaining]+['B-OWS-DATA-MEDIA-PROFILES'],'contracts':'contract-map.json','sourceMap':'java-source-map.json','observed':'summary.json','compatibility':'partial','wholeFeatureComplete':False,'wholeProductComplete':False,
 'evidenceReuse':'Previous Native0098 WFS evidence retained as historical after source changes; current primary-key fix binds only current scoped tests and fresh HTTP.'}
save(E/'assess-store-002-review.json',review)
scope.setdefault('assessments',[]).append({'id':review['assessmentId'],'path':rel(E/'assess-store-002-review.json'),'sha256':sha(E/'assess-store-002-review.json'),'findingIds':review['findingIds'],'remainingFindings':review['remainingFindings']})
save(R/'docs/compatibility/product-scope.json',scope)
summary={'status':'SCOPED_LOCAL_PRIMARY_KEYS_DEV_VERIFIED','assessment':'ASSESS-STORE-002','finding':finding['id'],'baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32',
 'nativeSha256':a['sha256'],'fixedReference':reference,'live':read(E/'primary-key-results.json'),'remainingQueryClassification':counts,'debug':{'fresh':439,'reusedRestApi':29,'scoped':468,'ignored':12},'releaseTests':{'fresh':439,'reusedRestApi':29,'scoped':468,'ignored':12},
 'clippy':'Six affected packages and subsequent GPKG test delta passed -Dwarnings; vendored dependency warnings retained.', 'admin':'380 tests/lint/production-build hash-reused; no fresh browser acceptance.',
 'preservedHistoricalFiles':len(reuse['historicalCanonicalFiles']),'sourceContractGroups':8,'wholeFeatureComplete':False,'wholeProductComplete':False,'allOwnedProcessesStopped':True,'packageInstallDeployment':False}
save(E/'summary.json',summary)
save(E/'gate-reuse.json',{'adminUnitTests':380,'adminBuildId':reuse['adminBuildId'],'adminInputs':reuse['adminInputs'],'adminOutputs':reuse['adminOutputs'],'restApi':read(E/'rest-api-test-reuse.json'),'roadmapToolTests':tool,'scope':'Exact file hashes verified; historical Native0098 whole-candidate tests are not reused for changed candidate.'})

# Archive only selected public evidence, never copied data, auth/state or build caches.
exclude={'checkpoint.json','raw-evidence.zip','raw-manifest.json','a-file-primary-key-visibility-receipt.json','final-audit.json','documentation-index.json','RESULT.ko.md'}
files=[p for p in E.iterdir() if p.is_file() and p.name not in exclude]
for directory in ['bodies','after-bodies','key-bodies','java-source']:
    files += [p for p in (E/directory).rglob('*') if p.is_file()]
raw={p.relative_to(E).as_posix():sha(p) for p in files}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
    for p in files: z.write(p,p.relative_to(E).as_posix())
save(E/'raw-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'files':raw,'scope':'Original public HTTP and Java source bytes; no auth, state, copied samples, targets or private logs.'})
inputs = a['source'] | reuse['adminInputs'] | tool['inputs']
for p in [R/'docs/releases/next.md',R/'resources/guides/local-vector-primary-keys-20261101/README.ko.md']:inputs[rel(p)]=sha(p)
outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name not in exclude}
outputs[rel(E/'raw-evidence.zip')]=sha(E/'raw-evidence.zip')
outputs[a['path']]=a['sha256']
gates={'live-http','admin-tests','admin-lint','admin-production-build',*finding['requiredGates']}
save(E/'a-file-primary-key-visibility-receipt.json',{'schemaVersion':1,'findingId':finding['id'],'baseline':summary['baselineCommit'],'reference':reference,'inputs':inputs,'outputs':outputs,
    'gates':[{'name':n,'exit':0,'evidence':'gates-final.json; primary-key-results.json; gate-reuse.json','scope':'Bounded GeoPackage visibility contract; unchanged Admin gates reused, no fresh UI or complete local-vector parity.'} for n in sorted(gates)],'scope':summary})
print('Local vector assessment/fix evidence bound; historical files preserved:',len(reuse['historicalCanonicalFiles']),flush=True)
