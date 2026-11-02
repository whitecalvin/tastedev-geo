"""Bind common contracts to Native29dc without rebasing historical candidates."""
from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
O=R/'resources/verification/reference3-vector-current-20261101'
P=R/'resources/verification/local-vector-source-20261102'
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
rel=lambda p:p.relative_to(R).as_posix()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(E/'artifact-reuse.json');assert sha(R/a['path'])==a['sha256']
assert all(sha(R/n)==h for n,h in a['source'].items())
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,n
assert sha(R/'docs/releases/next.md')==reuse['currentReleaseNotesSha256']
prior_gates=read(E/'gates-final.json');assert len(prior_gates)==6
gates=prior_gates;assert all(g['exit']==0 for g in gates)
matrix=read(E/'current-results.json');assert (matrix['count'],matrix['equal'],matrix['different'])==(627,597,30)
assert len(matrix['safety'])==9 and all(x['pass'] for x in matrix['safety'])
prior=read(O/'current-results.json')
delta=[i for i,(x,y) in enumerate(zip(prior['cases'],matrix['cases'],strict=True)) if any(x[k]!=y[k] for k in ['request','native','reference'])]
assert not delta
save(E/'candidate-delta.json',{'priorCandidateSha256':prior['nativeSha256'],'currentCandidateSha256':a['sha256'],'priorResultSha256':sha(O/'current-results.json'),'decisionChanges':delta,'knownDifferencesRetained':30,'scope':'Same requests and normalized decisions, not complete schema or rendered parity.'})
assert read(E/'common-current-results.json')['equal']==168
assert read(E/'native-configured-root-results.json')['equal']==117
assert read(E/'workspace-comparison.json')['equal']==282
assert read(E/'legacy-default-settings-root.json')['equal']==6
vis=read(E/'visibility-current-results.json');assert vis['pass'] and len(vis['cases'])==126 and len(vis['extra'])==6
admin=read(E/'admin-current-results.json');assert admin['pass'] and len(admin['cases'])==66 and admin['nativeSha256']==a['sha256']
assert admin['adminBuildId']==reuse['adminBuildId']
shutdown={n:read(E/n) for n in ['current-shutdown.json','common-current-shutdown.json','native-configured-r4-shutdown.json','visibility-current-shutdown.json','admin-current-shutdown.json','workspace-shutdown.json','legacy-shutdown.json','reference-live-shutdown.json']}
assert all(all(v for k,v in x.items() if 'Exited' in k or 'Closed' in k) for x in shutdown.values())
save(E/'shutdown.json',{'groups':shutdown,'allOwnedProcessesExited':True,'operatingDataTouched':False})
current=read(P/'a-local-vector-source-lifecycle-receipt.json')
for group in ['inputs','outputs']:
 for n,h in current[group].items():assert sha(R/n)==h,n
fresh={mode:read(E/(mode+'-gate.json')) for mode in ['debug','clippy','release']}
for g in fresh.values():
 assert g['exit']==0 and not g['changedDuringGate']
 for n,h in g['inputs'].items():assert sha(R/n)==h,n
assert fresh['debug']['passed']==fresh['release']['passed']
component_artifacts={}
# Current WFS/OWS code was unchanged, but its API dependency changed: run, do not promote old tests.
save(E/'native-gate-reuse.json',{'currentReceipt':rel(P/'a-local-vector-source-lifecycle-receipt.json'),'currentReceiptSha256':sha(P/'a-local-vector-source-lifecycle-receipt.json'),
 'verifiedLocalSourceTestsEach':442,'freshWfsOgcTestsEach':fresh['debug']['passed'],'freshWfsOgcIgnoredEach':fresh['debug']['ignored'],
 'currentNativeBuild':'schema-build-gate.json in currentReceipt evidence','freshGates':fresh,
 'scope':'Current Server/API/local442 Debug/Release and strict lint/build hashes reused. WFS/OWS dependency inputs changed: fresh Debug/Release and lint. Native executable preserved; no repeated application build.'})
tool=reuse['roadmapToolTests']
assert all(sha(R/n)==h for n,h in tool['inputs'].items()) and sha(R/tool['log'])==tool['sha256']
# Verify current fixed oracle against its audited runtime bytes, not just version text.
binding=read(E/'input-audit.json');B=R/'resources/verification/reference3-runtime-20261030'
assert binding['nativeSha256']==a['sha256']
for n,h in binding['libraries'].items():assert sha(B/'runtime'/n)==h,n
for n,h in binding['launcherInputs'].items():assert sha(Path(n))==h,n
assert sha(B/'launcher/ReferenceServer.class')==binding['launcherClassSha256']
summary={'status':'SCOPED_REFERENCE3_COMMON_REVALIDATED','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32',
 'nativeSha256':a['sha256'],'adminBuildId':admin['adminBuildId'],'currentReusedTestsEach':442,'freshWfsOgcTestsEach':fresh['debug']['passed'],'freshWfsOgcIgnoredEach':fresh['debug']['ignored'],
 'unchangedWfsOgcClosureReused':False,'adminTestsLintBuildReused':380,'roadmapToolTestsReused':21,'pairs':627,'equal':597,'knownDifferencesRetained':30,'candidateDecisionDeltas':0,'xmlSafety':9,
 'common':168,'configured':117,'configuredExtras':6,'visibility':126,'visibilityExtras':6,'workspace':282,'legacyDefaultXml':6,'adminHttp':63,'adminInjectedBrowser':3,
 'newProductDefectsObserved':0,'runtimeResume':{},
 'notRequalified':['PostGIS primary-key/runtime connection lifecycle and WFS write profiles on this new binary','Complete connection-delete UI','Full local vector sorting/write; current source lifecycle already separately scoped-verified','Extensions/community and whole-product/official QA'],
 'wholeProductComplete':False,'packageInstallDeployment':False,'referenceBinding':'input-audit.json'}
save(E/'summary.json',summary)
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','apps/admin','packaging/sample-data','Cargo.toml','Cargo.lock','rust-toolchain.toml'],text=True).splitlines()
inputs={n:sha(R/n) for n in sorted(set(names)) if '/.env' not in n and (R/n).is_file()}
tools={n:sha(R/n) for n in ['tools/product_roadmap.py','tools/test_product_roadmap.py']}
save(E/'candidate-inputs.json',{'inputs':inputs,'toolInputs':tools,'nativeSource':a['source'],'scope':'Current29dc candidate only; prior0784/0098 receipts remain immutable historical evidence.'})
excluded={'checkpoint.json','raw-evidence.zip','raw-evidence-manifest.json','public-copy-normalization.json','final-audit.json','documentation-index.json','RESULT.ko.md'}
top=[p for p in E.iterdir() if p.is_file() and p.name not in excluded and not p.name.endswith('-receipt.json')]
bodies=[q for p in E.iterdir() if p.is_dir() and p.name.endswith('-bodies') for q in p.rglob('*') if q.is_file()]
for n in ['common-current/responses','configured-current/responses','visibility-current/responses']:
 if (E/n).is_dir():bodies.extend(p for p in (E/n).rglob('*') if p.is_file())
raw={p.relative_to(E).as_posix():sha(p) for p in top+bodies}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
 for p in top+bodies:z.write(p,p.relative_to(E).as_posix())
normal={}
for p in top:
 if p.suffix=='.zip':continue
 text=p.read_text(encoding='utf-8');text='\n'.join(line.rstrip(' \t') for line in text.splitlines()).rstrip('\n')+'\n' if text.strip() else ''
 p.write_text(text,encoding='utf-8',newline='\n');normal[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
save(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'files':raw,'scope':'Public top files, fixed oracle ZIPs and allowlisted response bodies; private auth/state/users/registry/copied data/cache excluded.'})
save(E/'public-copy-normalization.json',normal)
scope=read(R/'docs/compatibility/product-scope.json');ids=read(O/'checkpoint.json')['qualifiedCommonUnits'];assert len(ids)==13
reference={k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':binding['runtimeRevision'],'qualification':'Frozen stock3.x core only; actual mixed fresh fixed-reference requests and immutable unchanged oracle cases.'}
outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name not in excluded and not p.name.endswith('-receipt.json')}
outputs.update({rel(E/'raw-evidence.zip'):sha(E/'raw-evidence.zip')});outputs.update(reuse['adminOutputs']);outputs.update(component_artifacts);outputs[a['path']]=a['sha256']
for f in scope['findings']:
 if f['id'] not in ids:continue
 previous=R/f['receipt'];target=E/previous.name
 required={'live-http','admin-tests','admin-lint','admin-production-build',*f.get('requiredGates',[])}
 save(target,{'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':reference,'inputs':inputs|tools,'outputs':outputs,
 'gates':[{'name':n,'exit':0,'evidence':'summary.json; gates-final.json; native-gate-reuse.json; preservation-reuse.json','scope':'Current common HTTP contracts and browser injection3; fresh WFS/OWS dependency gates and current442 component gates plus Admin380/lint/build hash-reused. No PostGIS/new full UI/whole-product promotion.'} for n in sorted(required)],'scope':summary,
 'historicalReceipt':{'path':rel(previous),'sha256':sha(previous),'policy':'Old candidate preserved byte-for-byte.'}})
 f['receipt']=rel(target);f['qualificationScope']='Native29dcff7b common decisions:627/168/117/126/282 +legacy6, AdminHTTP63/browser-injection3; hash-bound current/reused component gates. PostGIS runtime and complete UI separate.'
save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'qualifiedCommonUnits':ids,'next':'Read generated dependency/risk order.','overallComplete':False,'summary':'summary.json','allOwnedProcessesExited':True})
print(json.dumps({'qualifiedCommonUnits':len(ids),'candidate':a['sha256'],'knownDifferences':30,'historicalFiles':len(reuse['historicalCanonicalFiles'])}),flush=True)
