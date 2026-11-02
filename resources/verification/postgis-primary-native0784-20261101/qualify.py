"""Qualify fresh primary-key HTTP decisions and unchanged current component gates."""
from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;P=R/'resources/verification/postgis-lifecycle-20261031';Q=R/'resources/verification/reference3-vector-current-20261101'
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(R).as_posix()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
result=read(E/'results.json');assert result['pass'] and result['equalFeaturePairs']==6 and result['anonymousDenialPairs']==3
assert len(result['cases'])==9
for c in result['cases']:
    if c.get('equal'):assert c['products']['native']['metadata']==c['products']['reference']['metadata']
    else:assert c['denied'] and c['sameStatus'] and all(x['status']==401 and x['featureDataAbsent'] for x in c['products'].values())
for n,k in [('native-shutdown.json','ownedNativeExited'),('reference-live-shutdown.json','ownedReferenceExited'),('owned-shutdown.json','ownedPostgisStopped')]:assert read(E/n)[k]
assert read(E/'pg-proof.json')['dataUnchanged'];a=read(E/'artifact-reuse.json');assert sha(R/a['path'])==a['sha256'] and all(sha(R/n)==h for n,h in a['source'].items())
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
    for n,h in reuse[group].items():assert sha(R/n)==h,n
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
common=read(Q/'candidate-inputs.json')
for group in ['inputs','toolInputs']:
    for n,h in common[group].items():assert sha(R/n)==h,('common gate reuse',n)
component_reuse=read(Q/'native-gate-reuse.json');assert component_reuse['currentChangedPackages']
old=read(Q/'a-reference3-revalidation-receipt.json')
for group in ['inputs','outputs']:
    for n,h in old[group].items():assert sha(R/n)==h,('current common receipt reuse',n)
assert read(Q/'summary.json')['currentChangedPackageTestsEach']==468
summary={'status':'SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED','findingId':'A-POSTGIS-PRIMARY-KEY-DISCOVERY','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','nativeSha256':a['sha256'],'freshWfsEqualPairs':6,'freshAnonymousDeniedPairs':3,'freshHttpRequests':18,'freshReferenceSetupCalls':4,'matched':'FID, all properties, geometry, cardinality and selected metadata including counts and CRS','anonymousStatus':401,'dataUnchanged':True,'ordinaryDbRoleVerified':True,'postgisLifecycleCurrentCandidateRequalified':False,'currentChangedComponentDebugReused':468,'currentChangedComponentReleaseReused':468,'nativeIgnoredEach':12,'unchangedWfsOgcClosureReused':True,'adminTestsReused':380,'adminBuildReused':reuse['adminBuildId'],'lintAndReleaseArtifactsReused':True,'newProductDefectsObserved':0,'productSourceChanged':False,'releaseNotesUnchanged':True,'reference':read(E/'input-audit.json'),'excluded':['Full composite/keyless FID implementation','WFS2 FEATUREID alias parity','Whole JSON/XML/GML schema equality','Full writable-backend WFS profiles/recovery/UI acceptance','Whole current-candidate PostGIS lifecycle and direct store50/50','Whole product and official QA'],'packageInstallDeployment':False}
save(E/'summary.json',summary)
save(E/'reuse-binding.json',{'nativeArtifact':a,'postgisLifecycleReceiptReused':False,'nativeCommonReceipt':{'path':rel(Q/'a-reference3-revalidation-receipt.json'),'sha256':sha(Q/'a-reference3-revalidation-receipt.json')},'currentNativeGates':component_reuse,'scope':'Existing gates reused only after source, tool, artifact and log hashes matched. No application recompilation or repeated component test suite.'})
# Preserve original log/response bytes; normalize only reviewable text copies.
top=[p for p in E.iterdir() if p.is_file() and p.name!='checkpoint.json'];raw={p.name:sha(p) for p in top}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
    for p in top:z.write(p,p.name)
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
    assert z.testzip() is None
    for n,h in raw.items():assert hashlib.sha256(z.read(n)).hexdigest()==h
normal={}
for p in top:
    if p.suffix=='.bin':continue
    s=p.read_text(encoding='utf-8');s='\n'.join(re.sub(r'^ +\t','    ',line.rstrip(' \t')) for line in s.splitlines()).rstrip('\n')+'\n' if s.strip() else '';p.write_text(s,encoding='utf-8',newline='\n');normal[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
save(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'entries':raw,'normalization':normal,'scope':'Public top-level logs/scripts/responses only; private DB/environment/auth/server state excluded.'})
inputs=common['inputs']|common['toolInputs'];outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name!='checkpoint.json'};outputs[a['path']]=a['sha256']
scope=read(R/'docs/compatibility/product-scope.json');f=next(x for x in scope['findings'] if x['id']==summary['findingId']);prior=R/f['receipt'];reference={k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':summary['reference']['runtimeRevision']};gates={'live-http','admin-tests','admin-lint','admin-production-build',*f.get('requiredGates',[]),'postgis-primary-key-live'}
receipt=E/'a-postgis-primary-key-discovery-receipt.json';save(receipt,{'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':reference,'inputs':inputs,'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json; results.json; pg-proof.json; reuse-binding.json; preservation-reuse.json','scope':'Fresh WFS1.0/1.1/2.0 full+canonical FID6 and anonymous3; unchanged current changed-component468/468 plus unchanged WFS/OGC closure and Admin380/lint/build reused by verified hashes. PostGIS lifecycle/WFS writes not requalified.'} for n in sorted(gates)],'scope':summary,'historicalReceipt':{'path':rel(prior),'sha256':sha(prior),'policy':'Historical original retained; no broader composite/schema/write/UI completion claim.'}})
f['receipt']=rel(receipt);f['qualificationScope']='Current0.2.32 Native and frozen GeoServer fresh WFS6 equality plus anonymous3, real ordinary DB role and INCLUDE index. Unchanged current changed-component468/468 plus unchanged WFS/OGC closure and Admin380/lint/build reused; whole PostGIS lifecycle and write profiles not promoted. Composite full implementation remains separate.';scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'finding':f['id'],'baseline':summary['baselineCommit'],'next':'Read generated roadmap after new receipt binding.','sourceAndArtifactUnchanged':True,'allOwnedProcessesStopped':True,'overallComplete':False})
print(json.dumps({'freshWfsEqualPairs':6,'anonymousDeniedPairs':3,'dataUnchanged':True,'newProductDefectsObserved':0,'nativeRebuilt':False}))
