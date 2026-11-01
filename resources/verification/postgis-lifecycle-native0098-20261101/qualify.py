"""Bind only current Native0098 lifecycle behavior and verified reusable gates."""
from pathlib import Path
import ast,hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;Q=R/'resources/verification/reference3-cog-current-20261101'
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(R).as_posix()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(E/'artifact.json');assert sha(R/a['path'])==a['sha256'];assert all(sha(R/n)==h for n,h in a['source'].items())
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,(group,n)
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
common=read(Q/'a-reference3-revalidation-receipt.json')
for group in ['inputs','outputs']:
 for n,h in common[group].items():assert sha(R/n)==h,('current common reuse',n)
lint=read(E/'lint-reuse.json')
for group in ['inputs','logs']:
 for n,h in lint[group].items():assert sha(R/n)==h,n
component=read(E/'component-reuse.json')
for group in ['sourceInputs','logs']:
 for n,h in component[group].items():assert sha(R/n)==h,('component34/34 reuse',n)
java=read(E/'java-probe-binding.json');assert sha(R/java['classPath'])==java['classSha256'];assert sha(E/'LifeProbe.java')==java['sourceSha256'];assert sha(R/java['jdbcPath'])==java['jdbcSha256']
gates=read(E/'native-gates-final.json');assert len(gates)==4 and all(x['exit']==0 for x in gates)
counts={}
for mode in ['debug','release']:
 counts[mode]={}
 for prefix in ['components','lifecycle']:
  p=E/(prefix+'-'+mode+'.log');text=p.read_text(encoding='utf-8',errors='strict');counts[mode][prefix]=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',text)))
 assert counts[mode]=={'components':34,'lifecycle':2},counts
http=read(E/'candidate-http-results.json');tls=read(E/'tls-results.json');nh=read(E/'tls-http-results.json');rh=read(E/'reference-tls-http-results.json');deadline=read(E/'reference-timeouts.json')
assert len(http['cases'])==14 and len(tls['cases'])==8 and len(nh['cases'])==5 and len(rh['cases'])==6 and len(deadline['cases'])==2
assert all(x['dataUnchanged'] for x in [http,tls,nh,rh]);assert not http['oldMetadataDefectObserved'];assert http['nativeSha256']==a['sha256']==nh['nativeSha256']
for phase in ['before','restarted']:
 rows=[c for c in http['cases'] if c['phase']==phase and c['operation']=='GetFeature'];assert len(rows)==2 and rows[0]['features']==rows[1]['features']
assert all(c['success'] for c in http['cases'] if c['operation']=='DescribeFeatureType')
assert all(not c['success'] for c in http['cases'] if c['phase']=='down' and c['operation']=='GetFeature')
assert next(x for x in http['disconnects'] if x['product']=='native')['cancelledBeforeLockRelease']
for c in tls['cases']:
 assert c['nativePassed'] and c['referenceJdbc']['connected']==c['nativeExpectedConnected']
 if c['nativeExpectedConnected']:assert c['referenceJdbc']['cancelState']=='57014' and c['referenceJdbc']['followup']
for c in deadline['cases']:assert not c['connected'] and c['elapsedMs']>=750 and c['processMs']<4000
for c in rh['cases']:
 if c['success']:assert c['nativeFeaturesEqual']
 else:assert c['actualTlsFailure']
for name,key in [('candidate-shutdown.json','ownedNativeExited'),('tls-http-shutdown.json','ownedNativeExited'),('owned-shutdown.json','ownedPostgisStopped'),('reference-live-shutdown.json','ownedReferenceExited'),('reference-tls-live-shutdown.json','ownedReferenceExited')]:assert read(E/name)[key]
before=read(E/'fixture-before.json');after=read(E/'fixture-after.json');assert before['rowSha256']==after['rowSha256'];assert after['dataUnchanged']
for flag in ['rolsuper','rolcreatedb','rolcreaterole','rolbypassrls']:assert not before['ordinaryRole'][flag]
diagnostic=(E/'reference-tls/server.log').read_text(encoding='utf-8',errors='replace')
causes=[line.rstrip() for line in diagnostic.splitlines() if 'Caused by:' in line and any(x in line.lower() for x in ['pkix','hostnameverifier','sslhandshakeexception','certificateexception'])]
assert causes
(E/'reference-tls-causes.txt').write_text('\n'.join(causes)+'\n',encoding='utf-8')
summary={'status':'SCOPED_POSTGIS_LIFECYCLE_CURRENT_REVALIDATED','findingId':'A-POSTGIS-CONNECTION-LIFECYCLE','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','nativeSha256':a['sha256'],'reference':read(E/'input-audit.json'),'nativeTests':counts,'nativeComponentTestsReusedEach':34,'freshNativeLifecycleTestsEach':2,'tlsNativeJdbcPairs':8,'jdbcSilentDeadlines':2,'actualHttpChecks':25,'httpBreakdown':{'dbStopRestartDisconnect':14,'nativeTls':5,'referenceTls':6},'disconnects':http['disconnects'],'reusedNativeCommonDebug':436,'reusedNativeCommonRelease':436,'reusedNativeCommonIgnoredEach':8,'reusedComponentIgnoredEach':17,'unrunDirectDbEditDiscoveryEach':14,'tlsPositiveJdbcLoginTimeout':5,'silentJdbcLoginTimeout':1,'nativeTlsConnectTimeout':2,'harnessResume':'No current gate failure; prior positive JDBC budget5 retained.','adminTestsReused':380,'adminBuildId':reuse['adminBuildId'],'postgisLintFormatReused':True,'oldWholeLifecycleReceiptReused':False,'sourceChanged':False,'newProductDefectsObserved':0,'dataUnchanged':True,'allOwnedProcessesStopped':True,'historicalCanonicalFilesPreserved':len(reuse['historicalCanonicalFiles']),'referenceDifferences':['GeoTools Connection timeout is pool wait; Native uses bounded whole connection/initialization.','Native cancels disconnected blocked SQL before lock release; reference outcome and time recorded separately.','DB outage HTTP status/XML error differences remain.','Native require verifies CA+hostname; compared to JDBC VERIFY_FULL, not JDBC require.','GeoServer reload explicitly clears pools; Native reads process-local CA for new connections.'],'excluded':['Connection pool sizing/equivalence','DDL automatic rediscovery','Current-candidate WFS write/recovery profiles and full UI acceptance','Full JSON/XML/media error equivalence','Whole product and official QA'],'packageInstallDeployment':False}
save(E/'summary.json',summary)
save(E/'reuse-binding.json',{'currentCommonReceipt':{'path':rel(Q/'a-reference3-revalidation-receipt.json'),'sha256':sha(Q/'a-reference3-revalidation-receipt.json')},'postgisLint':lint,'nativeArtifact':a,'adminBuildId':reuse['adminBuildId'],'policy':'Current source/log/output hashes verified. No old whole-candidate lifecycle, PG50/50 or WFS-write qualification inferred.'})
next_unit='Read generated roadmap after new lifecycle receipt binding.'
bootstrap=read(E/'bootstrap-manifest.json')
bootstrap['finalScripts']={p.name:sha(p) for p in E.iterdir() if p.suffix in ['.py','.java']};save(E/'bootstrap-manifest.json',bootstrap)
for p in E.glob('*.py'):ast.parse(p.read_text(encoding='utf-8'),filename=p.name)
top=[p for p in E.iterdir() if p.is_file() and p.name not in ['checkpoint.json','raw-evidence.zip','raw-evidence-manifest.json','final-audit.json']];raw={p.name:sha(p) for p in top}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
 for p in top:z.write(p,p.name)
normal={}
for p in top:
 if p.suffix=='.bin':continue
 text=p.read_text(encoding='utf-8');text='\n'.join(re.sub(r'^ +\t','    ',line.rstrip(' \t')) for line in text.splitlines()).rstrip('\n')+'\n' if text.strip() else '';p.write_text(text,encoding='utf-8',newline='\n');normal[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
save(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'entries':raw,'normalization':normal,'scope':'Public top-level proof only; all runtime/auth/cert/key/DB directories excluded.'})
scope=read(R/'docs/compatibility/product-scope.json');finding=next(f for f in scope['findings'] if f['id']==summary['findingId']);prior=R/finding['receipt'];receipt=E/'a-postgis-connection-lifecycle-receipt.json';inputs=common['inputs'];inputs.update({n:h for n,h in lint['inputs'].items()})
outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name not in ['checkpoint.json','final-audit.json']};outputs[a['path']]=a['sha256'];outputs[java['classPath']]=java['classSha256']
names={'live-http','admin-tests','admin-lint','admin-production-build',*finding.get('requiredGates',[])}
save(receipt,{'schemaVersion':1,'findingId':finding['id'],'baseline':summary['baselineCommit'],'reference':{k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':summary['reference']['runtimeRevision']},'inputs':inputs,'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json; native-gates-final.json; candidate-http-results.json; tls-results.json; reuse-binding.json','scope':'Fresh current Native0098 lifecycle2/2 plus hash-reused component34/34, TLS8, JDBC silent2, HTTP25; exact unchanged common/Admin/lint/Release executable reused. No PG50/50, whole write/UI or pool equivalence claim.'} for n in sorted(names)],'scope':summary,'historicalReceipt':{'path':rel(prior),'sha256':sha(prior),'policy':'Historical original retained; current limited lifecycle result only.'}})
finding['receipt']=rel(receipt);finding['qualificationScope']='Current Native0098 lifecycle2 Debug/2 Release plus hash-reused component34/34, TLS8 pairs, JDBC silent2 and actual HTTP25. Common/Admin/lint/Release artifact unchanged and hash-reused; pool/error policy differences explicit.';scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'finding':finding['id'],'baseline':summary['baselineCommit'],'nativeSha256':a['sha256'],'next':next_unit,'allOwnedProcessesStopped':True,'overallComplete':False,'packageInstallDeployment':False})
print(json.dumps({'nativeTests':counts,'nativeComponentTestsReusedEach':34,'freshNativeLifecycleTestsEach':2,'tlsPairs':8,'jdbcSilent':2,'http':25,'newProductDefects':0,'nextExpected':next_unit}))
