"""Bind only the implemented local-vector source-generation contract."""
from pathlib import Path
import hashlib,json,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();rel=lambda p:p.relative_to(R).as_posix()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(E/'artifact.json');assert sha(R/a['path'])==a['sha256']
for n,h in a['source'].items():assert sha(R/n)==h,n
server='crates/tastegeo-server/src/lib.rs';gp='crates/tastegeo-store-geopackage/src/lib.rs'
release=read(E/'schema-release-gate.json');build=read(E/'schema-build-gate.json');fresh_debug=read(E/'schema-debug-gate.json')
assert release['exit']==build['exit']==fresh_debug['exit']==0
assert not release['changedDuringGate'] and not build['changedDuringGate'] and not fresh_debug['changedDuringGate']
assert release['inputs']==build['inputs']==fresh_debug['inputs']==a['source']
assert release['passed']==fresh_debug['passed']==302
assert release['ignored']==fresh_debug['ignored']==8
old_release=read(E/'release-gate.json')
assert old_release['exit']==0 and old_release['passed']==442
reuse_debug=read(E/'debug-current-reuse.json')
prefix=lambda b:hashlib.sha256(b.split(b'#[cfg(test)]',1)[0]).hexdigest()
assert sha(E/reuse_debug['previousSourceCopy'])==reuse_debug['priorGate']['inputs'][gp]
assert prefix((R/gp).read_bytes())==reuse_debug['prefixSha256']
for record in [old_release,read(E/'clippy-gate.json'),reuse_debug['priorGate']]:
 for n,h in record['inputs'].items():
  if n in [server,gp]:continue
  assert sha(R/n)==h,n
assert sha(R/gp)==old_release['inputs'][gp]
local_resume=read(E/'debug-resume-gates.json')
assert all(g['exit']==0 for g in local_resume)
local_debug=next(g for g in local_resume if g['name']=='debug-local')
assert local_debug['freshPassed']==119 and local_debug['freshIgnored']==1
assert sha(E/'debug-local.log')==local_debug['logSha256']
assert read(E/'debug-final.json')['freshLocal']==119

# Old server executable hashes are historical only; never reuse them for this fix.
unchanged={n:h for n,h in reuse_debug['unchangedTestExecutables'].items() if 'tastegeo_server' not in n and 'catalog_diagnostics' not in n}
for n,h in unchanged.items():assert sha(R/n)==h,n
reuse_debug={'scope':'API21 and local119 Debug unchanged; local140 Release unchanged. Server302 rerun in both configurations after the actual HTTP XSD defect fix.','unchangedTestExecutables':unchanged,'previousEvidence':'debug-current-reuse.json; debug-resume-gates.json; release-gate.json'}
debug={'pass':True,'scopedPassed':442,'ignored':9,'currentServer':302,'reusedUnchangedApiLocal':140,'scope':'Four affected packages, hash checked source/dependency closure; current server tests rerun.'}
release={'passed':442,'ignored':9,'freshServer':302,'reusedApiLocal':140}
assert read(E/'schema-clippy-gate.json')['exit']==0
assert read(E/'schema-format-check-gate.json')['exit']==0
live=read(E/'after-results.json');assert live['pass'] and live['featurePairs']==30 and live['blockedRequests']==54
assert live['ownedDisconnectRecovered'] and not live['operatingDataTouched']
assert read(E/'baseline.json')['defectReproduced']
assert read(E/'before-shutdown.json')['ownedNativeExited'] and read(E/'after-shutdown.json')['ownedNativeExited'] and read(E/'reference-live-shutdown.json')['ownedReferenceExited']
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,n
assert sha(R/'docs/releases/next.md')==reuse['currentReleaseNotesSha256']
tool=reuse['roadmapToolTests'];assert tool['passed']==21
for n,h in tool['inputs'].items():assert sha(R/n)==h,n
assert sha(R/tool['log'])==tool['sha256']
source_map=R/'resources/verification/store002-20261101/java-source-map.json'
save(E/'contract-map.json',{'finding':'A-LOCAL-VECTOR-SOURCE-LIFECYCLE','reference':'input-audit.json','priorSourceMap':rel(source_map),'priorSourceMapSha256':sha(source_map),
 'contracts':[
 {'id':'LOCAL-SOURCE-IDENTITY','implementation':'crates/tastegeo-datastore-api/src/local_source.rs','behavior':'Bounded private immutable copy; SHA256, native file ID, canonical path, size/mtime and optional-sidecar presence. Schema/query entry checks full source content; streams use one copy and fence completion.'},
 {'id':'SHAPEFILE-BUNDLE','implementation':'crates/tastegeo-store-shapefile/src/lib.rs','behavior':'One SHP/DBF/SHX/PRJ/optional CPG generation supplies encoding, schema, hints, spatial index and records. Preserve existing small metadata limits before copying.'},
 {'id':'GEOPACKAGE-BUNDLE','implementation':'crates/tastegeo-store-geopackage/src/lib.rs','behavior':'DB/WAL/rollback journal copied together and validated; cached descriptors, RTree hints, FID and SQL queries read the pinned snapshot. SQLite VM cancellation/closed-consumer interruption.'},
 {'id':'EXPLICIT-RELOAD','implementation':'Existing Server /rest/reload and catalog rebuilder','behavior':'Administrator reopens current source; reader403 cannot bypass stale-generation rejection. Compare actual normal/reopened WFS versions1.0/1.1/2.0 against fixed3.x.'}],
 'referencePolicy':'GeoServer hot-source status may differ. Native intentionally fails closed rather than combining previous metadata with newly opened source bytes.',
 'limits':['Canonical file paths, local Windows runtime only','2GiB/8files per adapter; private disk copy required','Not logical backup-set consistency, parent alias/mount switching, crash orphan reclamation, full SQL cancellation SLO, whole local writes/UI/raster/compatibility qualification']})
summary={'status':'SCOPED_LOCAL_VECTOR_SOURCE_LIFECYCLE_DEV_VERIFIED','findingId':'A-LOCAL-VECTOR-SOURCE-LIFECYCLE','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','nativeSha256':a['sha256'],
 'debug':debug,'release':{'passed':release['passed'],'ignored':release['ignored']},'strictLint':True,'format':True,'developmentReleaseBuild':True,
 'beforeDefect':'Old Native0784 accepted modified GeoPackage through cached schema and ignored PRJ generation change. Failed bootstrap/fixture attempts retained separately.',
 'httpFeaturePairsEqual':30,'httpStaleSchemaQueryRequestsBlocked':54,'readerCannotReload':True,'explicitReloadPreservesFeatureValuesAndFid':True,'walCommitCheckpointTest':True,'contentHashAndSameBytesReplacementTests':True,
 'originalSamplesUnchanged':live['originalFilesUnchanged'],'historicalFilesPreserved':len(reuse['historicalCanonicalFiles']),'adminTestsLintBuildReused':380,'toolTestsReused':21,
 'referencePolicy':'Frozen GeoServer3.x normal/reloaded feature equality; intentionally stricter Native hot-source safety is not exact status parity.',
 'scope':'Current canonical local vector readers only. No logical backup-set validation, parent-alias/mount transition, persistent operation/recovery-key change, crash orphan automatic reclamation, full SQL interruption latency, complete Admin workflow or whole-product acceptance.',
 'allOwnedProcessesStopped':True,'wholeFeatureComplete':False,'wholeProductComplete':False,'packageInstallDeployment':False}
save(E/'summary.json',summary)
save(E/'gate-reuse.json',{'debugCurrent':reuse_debug,'adminInputOutputHashes':'preservation-reuse.json','adminTestsReused':380,'toolTests':tool,'scope':'Only current production-byte-identical API/local-store successes and hash-verified unchanged Admin/tools reused; previous Native0784 whole-candidate runtime receipts remain historical.'})
scope=read(R/'docs/compatibility/product-scope.json');f=next(x for x in scope['findings'] if x['id']==summary['findingId'])
f.update(status='implemented-scoped',summary='Pin one immutable local vector file bundle for schema/index/query including WFS DescribeFeatureType and reject changed source generations until reopen; cancel source checks/readers without mixing file versions.',
 paths=['crates/tastegeo-datastore-api/src/local_source.rs','crates/tastegeo-store-shapefile/src/lib.rs','crates/tastegeo-store-geopackage/src/lib.rs','crates/tastegeo-store-geopackage/tests/source_generation.rs','crates/tastegeo-server/src/lib.rs'],
 acceptance=['Match pinned3.x normal/reopened WFS1.0/1.1/2.0 values/FIDs. Reject old schema/query after original or sidecar change, including same-byte atomic replacement; preserve original inputs.',
 'Prove SHA identity for restored-timestamp edits, optional sidecar presence/deletion, native file identity, committed WAL/checkpoint and explicit authorized reopen.',
 'Keep one reader snapshot during in-flight edits; verify cancellation, closed consumer, snapshot lifetime and bounded2GiB/8files. Do not claim semantic backup-set or crash cleanup equivalence.'],
 requiredGates=['local-source-debug','local-source-release-tests','local-source-clippy','server-release-build','local-source-http-differential'],
 receipt=rel(E/'a-local-vector-source-lifecycle-receipt.json'),qualificationScope='Current Windows Native:442 Debug/442 Release, private source snapshots, WFS30 equal pairs/54 blocked schema+query requests, explicit reload/reader403, WAL/checkpoint and identity/cancellation/lifetime tests. No whole-product or hot-replacement status parity.')
scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
excluded={'checkpoint.json','raw-evidence.zip','raw-evidence-manifest.json','public-copy-normalization.json','a-local-vector-source-lifecycle-receipt.json','RESULT.ko.md','documentation-index.json','final-audit.json'}
files=[p for p in E.iterdir() if p.is_file() and p.name not in excluded]
files += [p for p in (E/'after-bodies').rglob('*') if p.is_file()]
raw={p.relative_to(E).as_posix():sha(p) for p in files}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
 for p in files:z.write(p,p.relative_to(E).as_posix())
normal={}
for p in files:
 if p.parent!=E or p.suffix in ['.bin','.zip','.rs']:continue
 text=p.read_text(encoding='utf-8');text='\n'.join(s.rstrip(' \t') for s in text.splitlines()).rstrip('\n')+'\n' if text.strip() else ''
 p.write_text(text,encoding='utf-8',newline='\n');normal[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
save(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'files':raw,'scope':'Public inputs/logs, exact source snapshots for test-only reuse proof, HTTP bodies; no private auth, copied samples, runtime state or target/cache.'})
save(E/'public-copy-normalization.json',normal)
binding=read(E/'input-audit.json');reference={k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':binding['runtimeRevision']}
inputs=a['source']|reuse['adminInputs']|tool['inputs']|live['originalFilesUnchanged']
for p in [R/'docs/releases/next.md',R/'resources/guides/local-vector-source-lifecycle-20261102/README.ko.md']:inputs[rel(p)]=sha(p)
outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name not in excluded};outputs[rel(E/'raw-evidence.zip')]=sha(E/'raw-evidence.zip');outputs[a['path']]=a['sha256'];outputs.update(reuse_debug['unchangedTestExecutables'])
required={'live-http','admin-tests','admin-lint','admin-production-build',*f['requiredGates']}
save(E/'a-local-vector-source-lifecycle-receipt.json',{'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':reference,'inputs':inputs,'outputs':outputs,
 'gates':[{'name':n,'exit':0,'evidence':'summary.json; schema-debug-gate.json; schema-budget-debug.json; schema-release-gate.json; schema-clippy-gate.json; schema-build-gate.json; after-results.json; preservation-reuse.json; gate-reuse.json','scope':'Current bounded local-vector source lifecycle; current Server302 rerun in Debug/Release; unchanged API/local140 reused by hashes, unchanged Admin380/tools21 reused; no fresh full UI or complete product assertion.'} for n in sorted(required)],'scope':summary})
save(E/'checkpoint.json',{'status':summary['status'],'finding':f['id'],'next':'Read actual generated dependency/risk order.','nativeSha256':a['sha256'],'allOwnedProcessesStopped':True,'overallComplete':False,'summary':'summary.json'})
print(json.dumps({'debug':442,'release':442,'equalPairs':30,'blocked':54,'nativeSha256':a['sha256'],'historicalFiles':len(reuse['historicalCanonicalFiles'])}),flush=True)
