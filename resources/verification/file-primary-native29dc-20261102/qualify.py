from pathlib import Path
import ast,hashlib,json,subprocess,zipfile,xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
rel=lambda p:p.relative_to(R).as_posix()
def save(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(E/'artifact.json');assert sha(R/a['path'])==a['sha256']
for n,h in a['source'].items():assert sha(R/n)==h,n
before=read(E/'before-artifact.json');assert before['sha256']!=a['sha256'];assert sha(R/before['path'])==before['sha256']
source_delta=[n for n,h in a['source'].items() if before['source'].get(n)!=h]
assert source_delta==['crates/tastegeo-store-geopackage/src/lib.rs'],source_delta
gates={m:read(E/(m+'-gate.json')) for m in ['debug','clippy','release','build']}
for g in gates.values():assert g['exit']==0 and not g['changedDuringGate'] and g['inputs']==a['source']
assert gates['debug']['passed']==gates['release']['passed']==412
assert gates['debug']['ignored']==gates['release']['ignored']==9
assert read(E/'format-gate.json')['exit']==0
runtime=read(E/'final-runtime-final.json');assert runtime['pass'] and runtime['allHelpersExited'] and runtime['nativeSha256']==a['sha256']
main=read(E/'final-primary-key-results.json');absent=read(E/'final-absent-results.json');decl=read(E/'final-declaration-results.json')
for result,pairs,schemas in [(main,24,24),(absent,6,6),(decl,12,24)]:
 assert result['pass'] and result['nativeSha256']==a['sha256']
 assert result['featurePairsEqual']==pairs and result['schemaChecks']==schemas
 for n,h in result['sourceFilesUnchanged'].items():assert sha(R/n)==h,n
assert main['restartPreserved'] and main['roleInvalidNoMutationPhases']==4
assert absent['explicitParameterAbsent'] and absent['roleInvalidNoMutationPhases']==1
assert read(E/'native-absent-final-config.json')['explicitEntriesAfter']==read(E/'reference-absent-final-config.json')['explicitEntriesAfter']==0
assert len(main['schemaComparisons'])==12 and len(absent['schemaComparisons'])==3
assert all(x['pkOccurrenceAndNillableEqual'] for x in main['schemaComparisons']+absent['schemaComparisons'])
assert len(decl['cases'])==12 and all(x['featuresEqual'] for x in decl['cases'])
assert len(decl['schemas'])==24 and all(x['matches'] for x in decl['schemas'])
shutdown={}
for name in sorted(p.name for p in E.glob('*shutdown.json') if p.name!='owned-shutdown.json'):
 d=read(E/name);assert all(v for k,v in d.items() if 'Exited' in k);shutdown[name]=d
save(E/'owned-shutdown.json',{'groups':shutdown,'allOwnedProcessesStopped':True,'operatingDataTouched':False})
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,n
notes=read(E/'release-notes-proof.json');assert notes['count']==25 and notes['priorNotesPreserved'] and notes['explicitNotNullPreserved']
assert notes['currentSha256']==sha(R/'docs/releases/next.md')
tool=reuse['roadmapToolTests'];assert tool['passed']==21
for n,h in tool['inputs'].items():assert sha(R/n)==h,n
assert sha(R/tool['log'])==tool['sha256']
binding=read(E/'input-audit.json');base=R/'resources/verification/reference3-runtime-20261030'
for n,h in binding['libraries'].items():assert sha(base/'runtime'/n)==h,n
for n,h in binding['launcherInputs'].items():assert sha(Path(n))==h,n
assert sha(base/'launcher/ReferenceServer.class')==binding['launcherClassSha256']
assert binding['nativeSha256']==a['sha256']
def signature(body):
 ns='{http://www.w3.org/2001/XMLSchema}'
 return [{'name':x.get('name'),'type':x.get('type','').split(':')[-1]} for x in ET.fromstring(body).findall('.//'+ns+'complexType//'+ns+'sequence/'+ns+'element')]
historical=read(E/'schema-differences.json');old=R/'resources/verification/store002-20261101'
manifest=read(old/'raw-manifest.json');assert sha(old/'raw-evidence.zip')==manifest['archiveSha256']
stable=[]
with zipfile.ZipFile(old/'raw-evidence.zip') as z:
 for row in main['schemaComparisons']:
  if row['version']!='2.0.0':continue
  for product in ['native','reference']:
   n='key-bodies/'+product+'-'+row['phase']+'-schema.bin';b=z.read(n);assert hashlib.sha256(b).hexdigest()==manifest['files'][n]
   assert signature(b)==row[product];stable.append({'product':product,'phase':row['phase'],'fieldOrderAndTypesUnchanged':True})
save(E/'final-schema-differences.json',{'primaryKeyFullDeclarationMatches':True,'comparisons':main['schemaComparisons']+absent['schemaComparisons'],'explicitNotNull':decl['schemas'],'oldV2FieldSignatures':stable,'fullSchemaParity':False,'nextGeneralSchemaFinding':'B-LOCAL-VECTOR-TYPES-ENCODINGS','scope':'PK occurrence/nillability corrected. General column order, non-PK integer widths and geometry type gaps remain; no full-schema/GML parity claim.'})
summary={'status':'SCOPED_FILE_PRIMARY_KEY_SCHEMA_DEV_VERIFIED','findingId':'A-FILE-PRIMARY-KEY-VISIBILITY','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','nativeSha256':a['sha256'],'beforeNativeSha256':before['sha256'],'changedProductionFiles':source_delta,'debugPassed':412,'releasePassed':412,'ignoredEach':9,'strictLint':True,'developmentBuild':True,'featurePairsEqual':42,'schemaResponsesChecked':54,'schemaPrimaryKeyDeclarationsEqual':True,'permissionInvalidNoMutationPhases':5,'parameterAbsentProfileVerified':True,'explicitNotNullVerified':True,'physicalSchemaAndFidConstraintsPreserved':True,'restartPreserved':True,'newProductDefectsFixed':1,'fullSchemaParity':False,'generalSchemaGap':'B-LOCAL-VECTOR-TYPES-ENCODINGS','historicalFilesPreserved':len(reuse['historicalCanonicalFiles']),'adminTestsLintBuildReused':380,'toolTestsReused':21,'allOwnedProcessesStopped':True,'operatingDataTouched':False,'packageInstallDeployment':False,'wholeProductComplete':False,'limitations':['GeoPackage public primary-key descriptor contract only','General field order/types, full GML and write/UI workflows remain separate','2GiB/8-file local-source limit retained','Previous candidate whole-runtime receipts not promoted']}
save(E/'summary.json',summary)
save(E/'reuse-binding.json',{'adminInputsOutputs':'preservation-reuse.json','adminTestsReused':380,'toolTests':tool,'nativeBuildReused':False,'beforeCandidatePreserved':before['path'],'policy':'Current changed GeoPackage/Server412 per mode freshly verified. Other candidate whole-runtime proofs remain historical; no old whole-candidate gate promotion.'})
scope=read(R/'docs/compatibility/product-scope.json');f=next(x for x in scope['findings'] if x['id']==summary['findingId']);prior=R/f['receipt'];prior_hash=sha(prior)
f.update(status='implemented-scoped',summary='Match GeoPackage PK visibility, AUTOINCREMENT and declared NOT NULL semantics in public WFS schemas while preserving internal PK/FID constraints.',qualificationScope='Current Native public PK contract:412 Debug/412 Release,42 actual feature pairs and54 schema responses across WFS1.0/1.1/2.0, absent/false/true/restart, explicit NOT NULL and AUTOINCREMENT including empty tables, denied/invalid5; no complete schema/GML/write/UI parity.')
item='Match GeoServer XSD PK minOccurs/nillable using AUTOINCREMENT and declared NOT NULL, independently of implicit physical rowid non-nullability; preserve FID values and physical constraints.'
if item not in f['acceptance']:f['acceptance'].append(item)
target=E/'a-file-primary-key-visibility-receipt.json';f['receipt']=rel(target);scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
exclude={'checkpoint.json','raw-evidence.zip','raw-manifest.json','public-copy-normalization.json','a-file-primary-key-visibility-receipt.json','RESULT.ko.md','documentation-index.json','final-audit.json'}
top=[p for p in E.iterdir() if p.is_file() and p.name not in exclude]
bodies=[p for name in ['key-bodies','absent-bodies','declaration-bodies','final-key-bodies','final-absent-bodies','declaration-final-bodies','declaration-resume-bodies','declaration-seeded-bodies','declaration-bounded-bodies','declaration-exposed-bodies','declaration-checkpoint-bodies'] for p in (E/name).rglob('*') if p.is_file()]
raw={p.relative_to(E).as_posix():sha(p) for p in top+bodies}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
 for p in top+bodies:z.write(p,p.relative_to(E).as_posix())
normal={}
for p in top:
 if p.suffix in ['.rs','.bin','.zip']:continue
 text=p.read_text(encoding='utf-8');text='\n'.join(x.rstrip(' \t') for x in text.splitlines()).rstrip('\n')+'\n' if text.strip() else '';p.write_text(text,encoding='utf-8',newline='\n');normal[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
save(E/'raw-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'files':raw,'scope':'Public proof, original source snapshots and WFS bodies only; all auth/state/copied DB/private keys/runtime/cache directories excluded.'});save(E/'public-copy-normalization.json',normal)
inputs=a['source']|reuse['adminInputs']|tool['inputs']
for n in ['docs/releases/next.md','resources/guides/file-primary-key-schema-20261102/README.ko.md']:inputs[n]=sha(R/n)
outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name not in exclude};outputs[rel(E/'raw-evidence.zip')]=sha(E/'raw-evidence.zip');outputs[a['path']]=a['sha256'];outputs.update(reuse['adminOutputs'])
reference={k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':binding['runtimeRevision']}
required={'live-http','admin-tests','admin-lint','admin-production-build',*f['requiredGates']}
save(target,{'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':reference,'inputs':inputs,'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json; debug-gate.json; release-gate.json; final-runtime-final.json; reuse-binding.json','scope':'Current GP/Server412 per mode and actual PK42/54; Admin380 and tool21 hash-reused. No whole schema/UI/product acceptance.'} for n in sorted(required)],'scope':summary,'historicalReceipt':{'path':rel(prior),'sha256':prior_hash,'policy':'Historical original bytes retained.'}})
save(E/'checkpoint.json',{'status':summary['status'],'finding':f['id'],'nativeSha256':a['sha256'],'next':'Read regenerated risk/dependency order.','overallComplete':False,'allOwnedProcessesStopped':True})
print(json.dumps({'native':a['sha256'],'debug':412,'release':412,'featurePairs':42,'schemaResponses':54,'fixedDefects':1}),flush=True)
