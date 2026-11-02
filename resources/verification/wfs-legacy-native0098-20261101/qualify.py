from pathlib import Path
import hashlib,json,re,shutil,subprocess,zipfile,xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent;Q=R/'resources/verification/reference3-cog-current-20261101';P=R/'resources/verification/postgis-lifecycle-native0098-20261101';K=R/'resources/verification/postgis-primary-native0098-20261101'
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(R).as_posix()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(E/'artifact-reuse.json');assert sha(R/a['path'])==a['sha256'] and all(sha(R/n)==h for n,h in a['source'].items())
work={}
for product in ['native','reference']:
 for name,count in [('matrix',108),('capabilities',12),('roundtrip',10),('extra',24),('lock-commit',16)]:
  result=read(E/(product+'-'+name+'.json'));assert result['count']==count and not result.get('functionalFailures');work[product+'-'+name]=result
comparison=read(E/'legacy-selected-comparison.json');assert (comparison['equal'],comparison['different'])==(60,48)
assert read(E/'capabilities-comparison.json')['equal']==12 and read(E/'capabilities-comparison.json')['different']==0
assert all(x['readerAuthenticatedRead']==200 for x in read(E/'reader-preflight.json'))
rollback=read(E/'rollback-results.json');assert len(rollback['cases'])==12 and rollback['perRequestBeforeAfterDbEqualityAssertionsPassed']==12
assert all(v>=4 for v in read(E/'rollback-sql-proof.json')['actualCheckFailuresBySchema'].values())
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
follow={'finding':'B-OWS-DATA-MEDIA-PROFILES','legacySelectedDifferences':{'permissionEnvelopes':48},'accountBoundLockSafety':'Native deliberately rejects a different authenticated writer releasing another owner token; reference permits it. Existing Native safety is retained.','coordinateRounding':'Reprojected geometry differs at sub-ULP scale between runtimes; 1e-7 tolerance is used explicitly for geometry, not claimed as byte equality.','fullPayloadErrorAndFormats':'Still outside scoped validation; no whole-response or full legacy parity claim.'}
save(E/'followup-profiles.json',follow)
summary={'status':'SCOPED_LEGACY_WRITE_CURRENT_REVALIDATED','findingId':'A-WFS-LEGACY-WRITE-PROFILES','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','nativeSha256':a['sha256'],'workflowCasesPerProduct':108,'selectedEqual':60,'selectedDifferent':48,'capabilitiesPairsEqual':12,'geometryFidRoundtripPerProduct':10,'kvpOwnershipAtomicityPerProduct':24,'ownerCommitAnonymousAndReleasePerProduct':16,'sqlRollbackCases':12,'actualSqlCheckFailuresEach':4,'minimumRoleNoDdl':True,'readerPositiveRead':True,'priorFixtureDataUnchanged':True,'productSourceChanged':False,'applicationDefectsObserved':0,'harnessCorrections':['Resume owned PG after sandbox process/loopback restriction','Resume only final comparison after all12 per-request rollback checks passed; retain different foreign-release seed state and sub-ULP geometry as explicit limitations'],'nativeCommonDebugReleaseReused':436,'nativeIgnoredEach':8,'postgisLifecycleScopeReused':'current limited2/2 plus component34/34','adminTestsReused':380,'adminBuildReused':reuse['adminBuildId'],'reference':read(E/'input-audit.json'),'limitations':follow,'scope':'WFS1.0/1.1 bounded CRUD, XML/KVP locks, capabilities/settings at3levels, account permissions, owner token commit/release, DB CHECK rollback, GML2/3 XY/URN/reprojection/FID readback on single atomic PostGIS backend. Not full media/error/GML/UI or routed/multi-backend parity.','wholeProductComplete':False,'packageInstallDeployment':False}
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
scope=read(R/'docs/compatibility/product-scope.json');f=next(x for x in scope['findings'] if x['id']==summary['findingId']);previous=R/f['receipt'];receipt=E/'a-wfs-legacy-write-profiles-receipt.json';outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name!='checkpoint.json'};outputs[a['path']]=a['sha256'];reference={k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':summary['reference']['runtimeRevision']};gates={'live-http','admin-tests','admin-lint','admin-production-build',*f.get('requiredGates',[]),'wfs-legacy-writable-live','wfs-legacy-rollback-locks'}
save(receipt,{'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':reference,'inputs':common['inputs']|common['toolInputs'],'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json; workflow-comparison.json; rollback-results.json; native-restart-concurrency.json; gate-reuse.json','scope':'Fresh legacy108, capabilities12, geometry10, ownership/atomicity24 and owner commit16 per product; SQL rollback12 across both products. Unchanged current gates reused; full payload/error and mixed backend parity not promoted.'} for n in sorted(gates)],'scope':summary,'historicalReceipt':{'path':rel(previous),'sha256':sha(previous),'policy':'Previous candidate proof preserved unchanged.'}})
f['receipt']=rel(receipt);f['qualificationScope']='Current0.2.32 single minimum-role PostGIS: WFS1.0/1.1 matrix108 each,capabilities12 equal,geometry/FID10 each,ownership/atomicity24 each,owner commit16 each,SQL rollback12.60 selected equal/48 permission envelope differences; account-bound lock safety retained.'
scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'finding':f['id'],'next':'Read generated dependency/risk order.','allOwnedProcessesStopped':True,'overallComplete':False,'summary':'summary.json'})
print(json.dumps({'legacyCasesPerProduct':108,'selectedEqual':60,'selectedDifferent':48,'capabilitiesEqual':12,'rollback':12,'sourceChanged':False,'historicalCanonicalFiles':len(reuse['historicalCanonicalFiles'])}))
