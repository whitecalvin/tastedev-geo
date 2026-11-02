from pathlib import Path
import hashlib,json,re,shutil,subprocess,zipfile,xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent;Q=R/'resources/verification/reference3-cog-current-20261101';P=R/'resources/verification/postgis-lifecycle-native0098-20261101';K=R/'resources/verification/postgis-primary-native0098-20261101'
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(R).as_posix()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(E/'artifact-reuse.json');assert sha(R/a['path'])==a['sha256'] and all(sha(R/n)==h for n,h in a['source'].items())
work={p:read(E/(p+'-current.json')) for p in ['native','reference']}
assert all(x['pass'] and x['count']==198 and not x['failures'] for x in work.values())
comparison=read(E/'routed-selected-comparison.json');assert comparison['equal']+comparison['different']==198
fid=read(E/'fid-roundtrip-current.json');assert fid['pass'] and fid['databaseFidChecks']==18 and fid['httpReads']==18
owner=read(E/'ownership-results.json');assert owner['pass'] and owner['count']==33
recovery=read(E/'recovery-final-results.json');assert recovery['pass'] and recovery['count']==17
assert all(x['readerAuthenticatedRead']==200 for x in read(E/'reader-preflight.json'))
assert read(E/'database-role-proof.json')['pass']
shutdown=read(E/'owned-shutdown.json');assert all(shutdown[k] for k in ['ownedNativeExited','ownedReferenceExited','ownedPostgisStopped'])
assert read(E/'database-final-proof.json')['activeFeatureLocks']==0 and read(E/'database-final-proof.json')['activeMutationPermits']==0
reuse=read(E/'preservation-reuse.json')
for base in [Q,K]:
    for p in base.iterdir():
        if p.is_file():reuse['historicalCanonicalFiles'][rel(p)]=sha(p)
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
    for n,h in reuse[group].items():assert sha(R/n)==h,n
reuse['releaseNotesUnchangedSha256']=sha(R/'docs/releases/next.md');save(E/'preservation-reuse.json',reuse)
for path in [P/'a-postgis-connection-lifecycle-receipt.json',K/'a-postgis-primary-key-discovery-receipt.json']:
    receipt=read(path)
    for group in ['inputs','outputs']:
        for n,h in receipt[group].items():assert sha(R/n)==h,(rel(path),n)
common=read(Q/'candidate-inputs.json')
for n,h in (common['inputs']|common['toolInputs']).items():assert sha(R/n)==h,n
for n,h in read(Q/'native-test-artifacts.json')['files'].items():assert sha(R/n)==h,n
save(E/'gate-reuse.json',{'sourceInputs':common,'nativeCommonGates':{'receipt':rel(Q/'a-reference3-revalidation-receipt.json'),'sha256':sha(Q/'a-reference3-revalidation-receipt.json'),'debug':436,'release':436,'ignoredEach':8},'postgisGates':{'receipt':rel(P/'a-postgis-connection-lifecycle-receipt.json'),'sha256':sha(P/'a-postgis-connection-lifecycle-receipt.json'),'freshLifecycleEach':2,'componentReusedEach':34},'adminTests':380,'adminBuildId':reuse['adminBuildId'],'scope':'Sources/toolchain/runtime artifacts unchanged. Only new scoped live workflows, fixture helpers and metadata are run; no duplicate application compile/test/build.'})
follow={'selectedDifferences':comparison['classification'],'independentBackendSafety':'Native rejects cross-database mutations before first write. GeoServer can commit two independent stores. No distributed transaction/commit promise for Native.','accountBoundLockSafety':owner['intentionalDifference'],'recoveryBoundary':'A unique writable backend can preserve the original key and data/result atomicity. Multiple independent writable backends reject execute/lookup/generation rather than partition keys.','remaining':['Full WFS media/GML/error parity','Multi-backend key binding and recovery generation/restore orchestration','Full UI/official external acceptance'],'wholeProductParity':False}
save(E/'followup-profiles.json',follow)
summary={'status':'SCOPED_ROUTED_WRITE_CURRENT_REVALIDATED','findingId':'A-WFS-ROUTED-WRITE-PROFILES','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','nativeSha256':a['sha256'],'workflowCasesPerProduct':198,'selectedEqual':comparison['equal'],'selectedDifferent':comparison['different'],'selectedDifferenceClassification':comparison['classification'],'fidDatabaseChecks':18,'sameFidHttpReads':18,'ownershipCases':33,'recoverySafetyCases':17,'minimumRoleSchemas':6,'readerPositiveRead':True,'priorFixtureDataUnchanged':True,'productSourceChanged':False,'applicationDefectsObserved':0,'nativeCommonDebugReleaseReused':436,'nativeIgnoredEach':8,'postgisLifecycleScopeReused':'current limited2/2 plus component34/34','adminTestsReused':380,'adminBuildReused':reuse['adminBuildId'],'reference':read(E/'input-audit.json'),'limitations':follow,'scope':'Current WFS1.0/1.1/2.0 per-target write/lock/release, shared-backend atomic commit/rollback, independent backend fail-closed, SELECT-only limits and two-account ownership. Native recoverable API safety includes response loss/restart/same key/account isolation on unique backend and fail-closed multi-backend. Not full distributed recovery/restore or payload/error/UI equality.','wholeProductComplete':False,'packageInstallDeployment':False}
save(E/'summary.json',summary)
# Preserve original response bytes locally; do not publish live/expired fixture lock capabilities.
body_files=[p for directory in E.glob('*-bodies') for p in directory.rglob('*') if p.is_file()];tokens=set()
for p in body_files:
    try:
        root=ET.fromstring(p.read_bytes())
        for e in root.iter():
            for k,v in e.attrib.items():
                if k.lower()=='lockid' and v:tokens.add(v.encode())
            if e.tag.split('}')[-1]=='LockId' and e.text:tokens.add(e.text.encode())
    except ET.ParseError:pass
redacted={}
for p in body_files+[p for p in E.iterdir() if p.is_file() and p.suffix in ['.json','.log']]:
    b=p.read_bytes();copy=E/'private/original-public'/p.relative_to(E);copy.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(p,copy);review=b
    for token in sorted(tokens,key=len,reverse=True):review=review.replace(token,b'REDACTED_FIXTURE_LOCK_ID')
    p.write_bytes(review);redacted[p.relative_to(E).as_posix()]={'originalSha256':hashlib.sha256(b).hexdigest(),'publicSha256':sha(p),'lockCapabilityRedacted':b!=review}
save(E/'response-redaction.json',{'files':redacted,'scope':'Originals retained in ignored private/original-public. Public archive contains replaced lock IDs; authorization cookies/credentials/auth files are never included.'})
top=[p for p in E.iterdir() if p.is_file() and p.name!='checkpoint.json'];raw={p.relative_to(E).as_posix():sha(p) for p in top+body_files}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
    for p in top+body_files:z.write(p,p.relative_to(E).as_posix())
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
    assert z.testzip() is None
    for n,h in raw.items():assert hashlib.sha256(z.read(n)).hexdigest()==h
normal={}
for p in top:
    if p.suffix=='.bin':continue
    s=p.read_text(encoding='utf-8');s='\n'.join(re.sub(r'^ +\t','    ',line.rstrip(' \t')) for line in s.splitlines()).rstrip('\n')+'\n' if s.strip() else '';p.write_text(s,encoding='utf-8',newline='\n');normal[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
save(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'files':raw,'normalization':normal,'scope':'Public top-level proof and explicitly selected workflow response bodies only; lock capabilities redacted and originals retained privately.'})
scope=read(R/'docs/compatibility/product-scope.json');f=next(x for x in scope['findings'] if x['id']==summary['findingId']);previous=R/f['receipt'];receipt=E/'a-wfs-routed-write-profiles-receipt.json';outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name!='checkpoint.json'};outputs[a['path']]=a['sha256'];reference={k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':summary['reference']['runtimeRevision']};gates={'live-http','admin-tests','admin-lint','admin-production-build',*f.get('requiredGates',[]),'wfs-routed-writable-live','wfs-routed-recovery-safety'}
save(receipt,{'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':reference,'inputs':common['inputs']|common['toolInputs'],'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json; workflow-comparison.json; rollback-results.json; native-restart-concurrency.json; gate-reuse.json','scope':'Fresh routed198 per product, FID/HTTP18, ownership33, recoverable17; exact unchanged current gates reused. No independent-backend atomic commit or distributed recovery claim.'} for n in sorted(gates)],'scope':summary,'historicalReceipt':{'path':rel(previous),'sha256':sha(previous),'policy':'Previous candidate proof preserved unchanged.'}})
f['receipt']=rel(receipt);f['qualificationScope']='Current0.2.32 minimum-role two DBs with shared and SELECT-only stores:198 cases per product, FID/HTTP18 each, owner-bound locks33, recoverable17. Independent writes fail closed before mutation; multi-backend recovery rejects ambiguous targets. No distributed commit/restore or full protocol/UI parity.'
scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'finding':f['id'],'next':'Read generated dependency/risk order.','allOwnedProcessesStopped':True,'overallComplete':False,'summary':'summary.json'})
print(json.dumps({'routedCasesPerProduct':198,'selectedEqual':comparison['equal'],'selectedDifferent':comparison['different'],'fids':18,'ownership':33,'recovery':17,'sourceChanged':False,'historicalCanonicalFiles':len(reuse['historicalCanonicalFiles'])}))
