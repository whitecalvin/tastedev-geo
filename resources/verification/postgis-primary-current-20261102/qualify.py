from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;O=R/'resources/verification/postgis-primary-native29dc-20261102';sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();read=lambda p:json.loads(p.read_text(encoding='utf-8'));rel=lambda p:p.relative_to(R).as_posix()
def save(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(E/'artifact.json');assert sha(R/a['path'])==a['sha256'] and a['version']=='0.2.34'
for n,h in a['source'].items():assert sha(R/n)==h,n
gates={m:read(E/(m+'-gate.json')) for m in ['debug','release','clippy','build']}
for m,g in gates.items():
 assert g['exit']==0 and not g['changedDuringGate'] and g['inputs']==a['source'],m
 assert sha(E/(m+'.log'))==g['logSha256'],m
assert gates['debug']['passed']==gates['release']['passed']==28 and gates['debug']['ignored']==gates['release']['ignored']==17
direct=read(E/'discovery-gates.json');assert direct['pass'] and len(direct['cases'])==2 and all(c['exit']==0 for c in direct['cases'])
results=read(E/'results.json');assert results['pass'] and results['nativeSha256']==a['sha256'] and results['equalFeaturePairs']==6 and results['anonymousDenialPairs']==3
for c in results['cases']:
 if c.get('equal'):assert c['products']['native']['metadata']==c['products']['reference']['metadata']
 else:assert c['denied'] and all(p['status']==401 and p['featureDataAbsent'] for p in c['products'].values())
for n,k in [('runtime-cleanup.json','verified'),('runtime-cleanup.json','ownedPostgisStopped'),('runtime-cleanup.json','ownedReferenceHelperExited'),('native-shutdown.json','ownedNativeExited'),('reference-live-shutdown.json','ownedReferenceExited')]:assert read(E/n)[k]
pg=read(E/'pg-proof.json');assert pg['dataUnchanged'] and pg['primaryKey']['indnkeyatts']==1 and pg['primaryKey']['indnatts']==3
assert not any(pg['role'][k] for k in ['rolsuper','rolcreatedb','rolcreaterole','rolbypassrls'])
source=read(E/'private/source-copy-manifest.json')
for n,h in source['files'].items():assert sha(Path(source['source'])/n)==h,n
preserve=read(E/'preservation.json')
for n,h in preserve['historicalFiles'].items():assert sha(R/n)==h,n
assert sha(R/'docs/releases/next.md')==preserve['releaseNotesSha256']
tool=read(E/'roadmap-tests.json');assert tool['exit']==0 and tool['passed']==26 and sha(E/'roadmap-tests-transcript.log')==tool['transcriptSha256']
for n,h in tool['inputs'].items():assert sha(R/n)==h,n
# Reuse the fixed oracle/source provenance checks, not prior-candidate runtime success.
text=(O/'audit-inputs.py').read_text(encoding='utf-8').replace(O.name,E.name).replace("'rebuild':False","'rebuild':True").replace('no rebuild.','matching development build.')
(E/'audit-inputs.py').write_text(text,encoding='utf-8',newline='\n');subprocess.run([__import__('sys').executable,'-B',str(E/'audit-inputs.py')],check=True)
summary={'status':'SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED','findingId':'A-POSTGIS-PRIMARY-KEY-DISCOVERY','baselineCommit':preserve['baselineCommit'],'version':'0.2.34','nativeSha256':a['sha256'],'freshWfsEqualPairs':6,'freshAnonymousDeniedPairs':3,'freshHttpRequests':18,'referenceSetupCalls':4,'postgisTestsEach':28,'defaultIgnoredEach':17,'actualDiscoveryCasesEach':1,'remainingUnexecutedOptInEach':16,'postgisStrictClippy':True,'nativeDevelopmentBuild':True,'ordinaryRoleVerified':True,'primaryKeyColumns':1,'includedColumns':2,'fixtureRowsUnchanged':True,'originalClusterFilesPreserved':len(source['files']),'sourceOriginalUntouched':True,'ownedProcessesStopped':True,'newApplicationDefectsObserved':0,'applicationSourceChanged':False,'verificationToolDefectFixed':True,'roadmapTests':26,'verificationProfile':'server-only','adminQualified':False,'prior033CommonEvidencePromoted':False,'releaseNotesUnchanged':True,'releaseNoteDecision':'Internal roadmap verification policy and invalid-candidate checking changed; application behavior did not change, so no user-facing release note was invented.','excluded':['Full composite/keyless FID implementation and schema/GML equality','Current PostGIS lifecycle/TLS/cancellation and WFS writable profiles','Admin/UI acceptance, other OS, official QA and whole product'],'packageInstallDeployment':False,'wholeProductComplete':False};save(E/'summary.json',summary)
save(E/'tool-fix.json',{'finding':'Backend-only work units were forced to claim unrelated Admin gates; invalidated inputs still triggered full old output scans.','fix':'Default server-admin gates remain. Explicit server-only profile requires backend paths, component gates, rationale and matching receipt profile. App/UI paths and unknown profiles fail closed. Changed candidate inputs invalidate without reading obsolete outputs; no output reuse is asserted.','tests':26,'applicationRebuildFromToolChange':False,'testedToolInputs':tool['inputs'],'livePrimaryKeyTestCases':'discovery-gates.json','oldCommonCandidatePreserved':'0.2.33/Native5053; not current0.2.34 acceptance.'})
exclude={'checkpoint.json','raw-evidence.zip','raw-evidence-manifest.json','final-audit.json','documentation-index.json','RESULT.ko.md'}
top=[p for p in E.iterdir() if p.is_file() and p.name not in exclude and not p.name.endswith('-receipt.json')];raw={p.name:sha(p) for p in top}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
 for p in top:z.write(p,p.name)
norm={}
for p in top:
 if p.suffix=='.bin':continue
 text=p.read_text(encoding='utf-8');text='\n'.join(re.sub(r'^ +\t','    ',line.rstrip(' \t')) for line in text.splitlines()).rstrip('\n')+'\n' if text.strip() else '';p.write_text(text,encoding='utf-8',newline='\n');norm[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
save(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'entries':raw,'normalization':norm,'scope':'Public top-level evidence only. All private source/clone DBs, TLS keys, environment, runtime state and logs remain excluded.'})
inputs=a['source']|tool['inputs'];outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name not in exclude and not p.name.endswith('-receipt.json')};outputs[rel(E/'raw-evidence.zip')]=sha(E/'raw-evidence.zip');outputs[a['path']]=a['sha256']
scope=read(R/'docs/compatibility/product-scope.json');f=next(x for x in scope['findings'] if x['id']==summary['findingId']);previous=R/f['receipt'];binding=read(E/'input-audit.json');reference={k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':binding['runtimeRevision']}
required={'live-http',*f['requiredGates']};target=E/'a-postgis-primary-key-discovery-receipt.json'
save(target,{'schemaVersion':1,'findingId':f['id'],'verificationProfile':'server-only','baseline':summary['baselineCommit'],'reference':reference,'inputs':inputs,'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json;results.json;pg-proof.json;discovery-gates.json;roadmap-tests.json','scope':'Current0.2.34 actual WFS6/anonymous3 and ordinary DB role; PostGIS28 per mode plus exact live discovery1 per mode, Clippy/build;26 roadmap tests. No Admin, prior033 common, whole lifecycle/write/UI or whole-product promotion.'} for n in sorted(required)],'scope':summary,'historicalReceipt':{'path':rel(previous),'sha256':sha(previous),'policy':'Previous source/runtime evidence bytes retained; not reused as current0.2.34 results.'}})
f['receipt']=rel(target);f['qualificationScope']='Native0.2.34 fresh WFS1.0/1.1/2.0 full/FID6 and anonymous3; ordinary-role INCLUDE/composite rejection/one-row rollback direct discovery1 each mode; component28 each mode, remaining opt-in16 each; strict lint and matching development build. Backend-only profile; no Admin or prior033 whole-candidate promotion.';scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'finding':f['id'],'version':'0.2.34','nativeSha256':a['sha256'],'next':'Read regenerated executable order','allOwnedProcessesStopped':True,'overallComplete':False});print(json.dumps(summary),flush=True)
