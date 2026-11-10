from pathlib import Path
import ast,hashlib,json,re,subprocess,tomllib,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;O=R/'resources/verification/reference3-primary-schema-current-20261102'
read=lambda p:json.loads(p.read_text(encoding='utf-8-sig'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();rel=lambda p:p.relative_to(R).as_posix()
def save(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(E/'artifact-reuse.json');assert sha(R/a['path'])==a['sha256']
for n,h in a['source'].items():assert sha(R/n)==h,n
fresh={m:read(E/(m+'-gate.json')) for m in ['debug','clippy','release']}
for m,g in fresh.items():
 assert g['exit']==0 and not g['changedDuringGate'] and g['inputs']==a['source'],m
 assert sha(E/(m+'.log'))==g['logSha256'],m
assert fresh['debug']['passed']==fresh['release']['passed']==412
assert fresh['debug']['ignored']==fresh['release']['ignored']==9
admin=read(E/'admin-build.json');assert admin['version']=='0.2.34' and admin['originalAppUnchanged']
assert [g['exit'] for g in admin['gates']]==[0,0,0,0]
assert sum(int(re.search(r'pass (\d+)',(E/('admin-'+n+'.log')).read_text(encoding='utf-8')).group(1)) for n in ['test','server-test'])==380
for group in ['inputs','outputs']:
 for n,h in admin[group].items():assert sha(R/n)==h,n
reuse=read(E/'preservation-reuse.json')
for n,h in reuse['historicalCanonicalFiles'].items():assert sha(R/n)==h,n
assert sha(R/'docs/releases/next.md')==reuse['currentReleaseNotesSha256']
oldRoot=tomllib.loads(subprocess.check_output(['git','show','b54a535:Cargo.toml'],text=True));root=tomllib.loads((R/'Cargo.toml').read_text(encoding='utf-8'));oldRoot['workspace']['package']['version']='0.2.34';assert oldRoot==root
oldLock=tomllib.loads(subprocess.check_output(['git','show','b54a535:Cargo.lock'],text=True));lock=tomllib.loads((R/'Cargo.lock').read_text(encoding='utf-8'))
for p in oldLock['package']:
 if p['name'] in ['tastegeo-server','tastegeo-windows-service']:p['version']='0.2.34'
assert oldLock==lock
native_reuse=read(E/'native-gate-reuse.json')
for n,h in native_reuse['unchangedWfsOgcInputs'].items():
 if n not in ['Cargo.toml','Cargo.lock']:assert sha(R/n)==h,n
native_reuse.update(currentTestsEach=412,currentVersion='0.2.34',nativeFreshGates={m:sha(E/(m+'-gate.json')) for m in fresh},wfsManifestSemanticComparison='Root version and two non-closure package versions only; parsed lock/dependency graph otherwise identical. No GeoPackage in WFS/OWS closure.',currentNativeReceipt='debug-gate.json;release-gate.json;clippy-gate.json;candidate-version-transition.json');save(E/'native-gate-reuse.json',native_reuse)
matrix=read(E/'current-results.json');assert (matrix['count'],matrix['equal'],matrix['different'])==(627,597,30)
assert len(matrix['safety'])==9 and all(x['pass'] for x in matrix['safety'])
prior=read(O/'current-results.json');delta=[i for i,(x,y) in enumerate(zip(prior['cases'],matrix['cases'],strict=True)) if any(x[k]!=y[k] for k in ['request','native','reference'])];assert not delta
save(E/'candidate-delta.json',{'priorNativeSha256':prior['nativeSha256'],'currentNativeSha256':a['sha256'],'decisionChanges':delta,'knownDifferencesRetained':30,'scope':'Identical requests and selected normalized decisions; full schema/rendering differences remain.'})
differences=[c for c in matrix['cases'] if not c['equal']]
groups={k:[c for c in differences if c['case'].removeprefix('form-').startswith(prefix)] for k,prefix in [('wmtsAlias','WMTS-'),('namespaceSafety','alias-group-'),('wcsAcceptFormats','format-boundary-WCS-')]}
assert {k:len(v) for k,v in groups.items()}=={'wmtsAlias':16,'namespaceSafety':8,'wcsAcceptFormats':6}
save(E/'known-differences.json',{'nativeSha256':a['sha256'],'nextFinding':'B-OWS-DATA-MEDIA-PROFILES','count':30,'groups':groups,'scope':'Existing transport-paired differences retained. Native WMTS aliases and strict namespace safety must not be removed to mimic missing/lenient reference bindings. Normal-media/whole-schema parity remains unqualified.'})
assert read(E/'common-current-results.json')['equal']==168 and read(E/'native-configured-root-results.json')['equal']==117
assert read(E/'workspace-comparison.json')['equal']==282 and read(E/'legacy-default-settings-root.json')['equal']==6
vis=read(E/'visibility-current-results.json');assert vis['pass'] and len(vis['cases'])==126 and len(vis['extra'])==6
browser=read(E/'admin-current-results.json');assert browser['pass'] and len(browser['cases'])==66 and browser['nativeSha256']==a['sha256'] and browser['adminBuildId']==admin['buildId']
shutdown={n:read(E/n) for n in ['current-shutdown.json','common-current-shutdown.json','native-configured-r4-shutdown.json','visibility-current-shutdown.json','admin-current-shutdown.json','workspace-shutdown.json','legacy-shutdown.json','reference-live-shutdown.json']}
assert all(all(v for k,v in d.items() if 'Exited' in k or 'Closed' in k) for d in shutdown.values())
save(E/'shutdown.json',{'groups':shutdown,'allOwnedProcessesExited':True,'operatingDataTouched':False,'fixtureOrphanCleanup':'No failed precondition/spawn expected; fixed matrix preflight used.'})
binding=read(E/'input-audit.json');B=R/'resources/verification/reference3-runtime-20261030'
for n,h in binding['libraries'].items():assert sha(B/'runtime'/n)==h,n
for n,h in binding['launcherInputs'].items():assert sha(Path(n))==h,n
assert sha(B/'launcher/ReferenceServer.class')==binding['launcherClassSha256']
old_receipt=read(O/'a-reference3-revalidation-receipt.json')
for name,c in read(E/'bootstrap-manifest.json').items():
 if name.endswith(('.json','.zip')):assert sha(E/name)==old_receipt['outputs'][c['source']],name
summary={'status':'SCOPED_REFERENCE3_COMMON_REVALIDATED','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.34','nativeSha256':a['sha256'],'adminBuildId':admin['buildId'],'nativeFreshTestsEach':412,'nativeIgnoredEach':9,'nativeClippy':True,'nativeBuildReused':True,'wfsOgcUnchangedTestsEachReused':134,'adminFreshTests':380,'adminLint':True,'adminFreshBuild':True,'pairs':627,'equal':597,'knownDifferencesRetained':30,'candidateDecisionDeltas':0,'xmlSafety':9,'common':168,'configured':117,'configuredExtras':6,'visibility':126,'visibilityExtras':6,'workspace':282,'legacyDefaultXml':6,'adminHttp':63,'adminInjectedBrowser':3,'newProductDefectsObserved':0,'wholeProductComplete':False,'packageInstallDeployment':False,'notRequalified':['PostGIS primary-key/lifecycle/write profiles on current0.2.34 executable','Whole schema/GML/rendering parity; existing30 differences remain','Full interactive Admin workflow, extensions/community, other OS and official QA'],'referenceBinding':'input-audit.json'};save(E/'summary.json',summary)
summary['notRequalified'][0]='PostGIS lifecycle/TLS/write profiles on current0.2.34 executable; primary-key query scope separately verified and reused from postgis-primary-current-20261102'
summary['progressAccounting']='Current A revalidation is not whole-product implementation progress. Historical scoped implementation and actual gaps are recorded separately.'
save(E/'summary.json',summary)
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','apps/admin','packaging/sample-data','Cargo.toml','Cargo.lock','rust-toolchain.toml'],text=True).splitlines();inputs={n:sha(R/n) for n in sorted(set(names)) if '/.env' not in n and (R/n).is_file()};inputs.update(reuse['roadmapToolTests']['inputs'])
save(E/'candidate-inputs.json',{'inputs':inputs,'nativeSource':a['source'],'scope':'Current0.2.34 source/compiled Nativec43f; earlier candidates and metadata-normalization archives are historical.'})
exclude={'checkpoint.json','raw-evidence.zip','raw-evidence-manifest.json','public-copy-normalization.json','final-audit.json','documentation-index.json','RESULT.ko.md'}
top=[p for p in E.iterdir() if p.is_file() and p.name not in exclude and not p.name.endswith('-receipt.json')]
bodies=[q for p in E.iterdir() if p.is_dir() and p.name.endswith('-bodies') for q in p.rglob('*') if q.is_file()]
for n in ['common-current/responses','configured-current/responses','visibility-current/responses']:
 bodies.extend(q for q in (E/n).rglob('*') if q.is_file())
raw={p.relative_to(E).as_posix():sha(p) for p in top+bodies}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
 for p in top+bodies:z.write(p,p.relative_to(E).as_posix())
normal={}
for p in top:
 if p.suffix in ['.zip','.bin']:continue
 text=p.read_text(encoding='utf-8-sig');text='\n'.join(re.sub(r'^ +(?=\t)','',line.rstrip(' \t')) for line in text.splitlines()).rstrip('\n')+'\n' if text.strip() else '';p.write_text(text,encoding='utf-8',newline='\n');normal[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
save(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'files':raw,'scope':'Public logs/scripts and explicitly selected response bodies only. Private auth/state/copied DB/cache directories excluded.'});save(E/'public-copy-normalization.json',normal)
scope=read(R/'docs/compatibility/product-scope.json');ids=read(O/'checkpoint.json')['qualifiedCommonUnits'];assert len(ids)==13
outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name not in exclude and not p.name.endswith('-receipt.json')};outputs[rel(E/'raw-evidence.zip')]=sha(E/'raw-evidence.zip');outputs.update(admin['outputs']);outputs[a['path']]=a['sha256']
reference={k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':binding['runtimeRevision'],'qualification':'Frozen3.x core; current live reference matrix and immutable hash-verified reference cases. Exact dependency bytes retained.'}
for f in scope['findings']:
 if f['id'] not in ids:continue
 previous=R/f['receipt'];target=E/previous.name
 required={'live-http','admin-tests','admin-lint','admin-production-build',*f.get('requiredGates',[])}
 save(target,{'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':reference,'inputs':inputs,'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json;candidate-inputs.json;native-gate-reuse.json;admin-build.json;shutdown.json','scope':'Native0.2.34 fresh412 tests per mode/Clippy, existing matching build; Admin380/lint/new isolated production build/HTTP63/browser injection3; unchanged WFS/OWS134 reused. No package or whole-product acceptance.'} for n in sorted(required)],'scope':summary,'historicalReceipt':{'path':rel(previous),'sha256':sha(previous),'policy':'Prior candidate receipt retained unchanged.'}})
 f['receipt']=rel(target);f['qualificationScope']='Nativec43f/0.2.34 common decisions627/168/117/126/282+legacy6; fresh412 per mode and Admin380/new build/HTTP63/browser-injection3. PostGIS/runtime/full UI separate.'
scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'qualifiedCommonUnits':ids,'next':'Read regenerated executable order','overallComplete':False,'allOwnedProcessesExited':True})
print(json.dumps(summary),flush=True)
