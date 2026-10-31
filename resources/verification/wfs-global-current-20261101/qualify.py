from pathlib import Path
import hashlib,json,re,shutil,subprocess,zipfile,xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent;Q=R/'resources/verification/reference3-current-20261031';P=R/'resources/verification/postgis-lifecycle-20261031';K=R/'resources/verification/postgis-primary-current-20261101'
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(R).as_posix()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(E/'artifact-reuse.json');assert sha(R/a['path'])==a['sha256'] and all(sha(R/n)==h for n,h in a['source'].items())
work={p:read(E/(p+'-current.json')) for p in ['native','reference']};assert all(x['pass'] and x['count']==96 for x in work.values())
comparison=read(E/'workflow-comparison.json');assert (comparison['equal'],comparison['different'])==(68,28)
assert all(x['readerAuthenticatedRead']==200 for x in read(E/'reader-preflight.json'))
assert len(read(E/'rollback-results.json')['cases'])==6 and read(E/'rollback-results.json')['realCheckFailureSeenInOwnedPgLog']
assert read(E/'rollback-results.json')['nativeReferenceBusinessRowsEqual'] and read(E/'rollback-results.json')['lockFeaturesAndMutationPermitsReleased']
assert len(read(E/'settings-xml-results.json')['cases'])==6
restart=read(E/'native-restart-concurrency.json');assert restart['pass'] and len(restart['cases'])==7
shutdown=read(E/'owned-shutdown.json');assert shutdown['ownedNativeExited'] and shutdown['ownedReferenceExited'] and shutdown['ownedPostgisStopped']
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
save(E/'gate-reuse.json',{'sourceInputs':common,'nativeCommonGates':{'receipt':rel(Q/'a-reference3-revalidation-receipt.json'),'sha256':sha(Q/'a-reference3-revalidation-receipt.json'),'debug':436,'release':436,'ignoredEach':8},'postgisGates':{'receipt':rel(P/'a-postgis-connection-lifecycle-receipt.json'),'sha256':sha(P/'a-postgis-connection-lifecycle-receipt.json'),'debug':50,'release':50},'adminTests':380,'adminBuildId':reuse['adminBuildId'],'scope':'Sources/toolchain/runtime artifacts unchanged. Only new scoped live workflows, fixture helpers and metadata are run; no duplicate application compile/test/build.'})
follow={'finding':'B-OWS-DATA-MEDIA-PROFILES','existingWorkflowDifferences':{'count':28,'permissionEnvelopes':24,'lockErrorLocator':4},'additionalMeasuredRestProfiles':[{'case':'Valid XML body sent to settings.json','reference':200,'native':415,'scope':'Native existing suffix-wins input contract; canonical settings.xml succeeds in both. Full cross-media compatibility remains pending.'},{'case':'Invalid XML serviceLevel enum','reference':500,'native':400,'scope':'Both preserve settings. Reference XStream enum conversion failure and Native controlled validation response differ.'}],'wholeProductParity':False}
save(E/'followup-profiles.json',follow)
summary={'status':'SCOPED_WFS2_GLOBAL_LEVELS_CURRENT_REVALIDATED','findingId':'A-WFS-GLOBAL-SERVICE-LEVELS','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','nativeSha256':a['sha256'],'workflowCasesPerProduct':96,'workflowSelectedEqual':68,'workflowSelectedDifferences':28,'rollbackCases':6,'canonicalXmlPartialInvalidCases':6,'restartInvalidRoleFallbackCases':6,'concurrentRequests':60,'readerReadPreflight':True,'minimumRoleNoDdl':True,'lockReleaseVerified':True,'priorFixtureDataUnchanged':True,'productSourceChanged':False,'applicationDefectsObserved':0,'harnessCorrections':['User REST service path and valid-reader preflight','Explicit operator lock migration before startup','Serial sequence grant after ownership transfer'],'nativeCommonDebugReleaseReused':436,'nativeIgnoredEach':8,'postgisDebugReleaseReused':50,'adminTestsReused':380,'adminBuildReused':reuse['adminBuildId'],'reference':read(E/'input-audit.json'),'limitations':follow,'scope':'Global WFS2 level settings, canonical JSON/XML, capabilities across three versions, real single-backend DML/locks/rollback/roles and Native restart/concurrency. Legacy actual writes, routed/mixed backend atomicity and full error/media/UI contracts remain separate.','wholeProductComplete':False,'packageInstallDeployment':False}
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
for p in body_files:
    b=p.read_bytes();copy=E/'private/original-bodies'/p.relative_to(E);copy.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(p,copy);review=b
    for token in sorted(tokens,key=len,reverse=True):review=review.replace(token,b'REDACTED_FIXTURE_LOCK_ID')
    p.write_bytes(review);redacted[p.relative_to(E).as_posix()]={'originalSha256':hashlib.sha256(b).hexdigest(),'publicSha256':sha(p),'lockCapabilityRedacted':b!=review}
save(E/'response-redaction.json',{'files':redacted,'scope':'Originals retained in ignored private/original-bodies. Public archive contains replaced lock IDs; authorization cookies/credentials/auth files are never included.'})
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
scope=read(R/'docs/compatibility/product-scope.json');f=next(x for x in scope['findings'] if x['id']==summary['findingId']);previous=R/f['receipt'];receipt=E/'a-wfs-global-service-levels-receipt.json';outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name!='checkpoint.json'};outputs[a['path']]=a['sha256'];reference={k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':summary['reference']['runtimeRevision']};gates={'live-http','admin-tests','admin-lint','admin-production-build',*f.get('requiredGates',[]),'wfs-global-writable-live','wfs-global-rollback-restart'}
save(receipt,{'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':reference,'inputs':common['inputs']|common['toolInputs'],'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json; workflow-comparison.json; rollback-results.json; native-restart-concurrency.json; gate-reuse.json','scope':'Fresh minimum-role96 per product,6 rollback,canonical XML6 and Native restart/concurrent60. Unchanged current component/Admin gates reused; full legacy/routed/UI/error parity not promoted.'} for n in sorted(gates)],'scope':summary,'historicalReceipt':{'path':rel(previous),'sha256':sha(previous),'policy':'Previous candidate proof preserved unchanged.'}})
f['receipt']=rel(receipt);f['qualificationScope']='Current0.2.32 single writable backend: minimum-role96 per product, rollback6, canonical XML6, restart/concurrent60.68 selected pairs equal/28 permission/locator differences; mixed REST formats/enum error profiles remain pending.'
pending=next(x for x in scope['findings'] if x['id']=='B-OWS-DATA-MEDIA-PROFILES');pending.setdefault('acceptance',[]).append('Include global service settings mixed suffix/input media and invalid XML enum error profiles measured in resources/verification/wfs-global-current-20261101/followup-profiles.json; do not silently promote them from canonical-path success.')
scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'finding':f['id'],'next':'Read generated dependency/risk order.','allOwnedProcessesStopped':True,'overallComplete':False,'summary':'summary.json'})
print(json.dumps({'workflowCasesPerProduct':96,'selectedEqual':68,'selectedDifferent':28,'rollback':6,'xmlProfiles':6,'concurrentRequests':60,'sourceChanged':False,'historicalCanonicalFiles':len(reuse['historicalCanonicalFiles'])}))
