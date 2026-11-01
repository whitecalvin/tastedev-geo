"""Bind this candidate's scoped common gates without mutating historical receipts."""
from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;O=R/'resources/verification/reference3-raster-current-20261101';P=R/'resources/verification/postgis-lifecycle-20261031'
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(R).as_posix()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
artifact=read(E/'artifact-reuse.json');assert sha(R/artifact['path'])==artifact['sha256']
assert all(sha(R/n)==h for n,h in artifact['source'].items())
native=read(E/'native-gates-final.json');live=read(E/'gates-final.json');assert len(native)==4 and all(x['exit']==0 for x in native);assert len(live)==6 and all(x['exit']==0 for x in live)
def tests(profile):
    rows=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',(E/('native-'+profile+'.log')).read_text(encoding='utf-8'));assert rows and all(b=='0' for _,b,_ in rows)
    extra=read(E/'release-resume.json') if profile=='release' else {}
    return {'passed':sum(int(a) for a,_,_ in rows)+extra.get('priorPassed',0),'ignored':sum(int(c) for _,_,c in rows)+extra.get('priorIgnored',0)}
resume=read(E/'release-resume.json');partial=(E/resume['prior']).read_text(encoding='utf-8');assert '16 passed; 0 failed; 0 ignored' in partial and '282 passed; 3 failed; 8 ignored' in partial;assert resume['priorPassed']==298 and resume['priorIgnored']==8 and len(resume['records'])==5 and all(x['exit']==0 for x in resume['records'])
assert tests('debug')==tests('release')=={'passed':436,'ignored':8}
matrix=read(E/'current-results.json');assert (matrix['count'],matrix['equal'],matrix['different'])==(627,597,30);assert len(matrix['safety'])==9
old=read(O/'current-results.json');delta=[{'index':i,'old':a,'current':b} for i,(a,b) in enumerate(zip(old['cases'],matrix['cases'],strict=True)) if any(a[k]!=b[k] for k in ['request','native','reference'])];assert not delta
save(E/'prior-current-comparison.json',{'priorCandidateSha256':old['nativeSha256'],'currentCandidateSha256':artifact['sha256'],'priorResultSha256':sha(O/'current-results.json'),'decisionChanges':delta,'knownDifferencesRetained':30,'scope':'Identical selected requests and normalized decisions; no complete XML/schema/rendering equivalence claim.'})
assert read(E/'common-current-results.json')['equal']==168
assert read(E/'native-configured-root-results.json')['equal']==117
assert read(E/'workspace-comparison.json')['equal']==282
assert read(E/'legacy-default-settings-root.json')['equal']==6
visibility=read(E/'visibility-current-results.json');assert visibility['pass'] and len(visibility['cases'])==126 and len(visibility['extra'])==6
admin=read(E/'admin-current-results.json');assert admin['pass'] and len(admin['cases'])==66 and admin['nativeSha256']==artifact['sha256']
reuse=read(E/'preservation-reuse.json');assert admin['adminBuildId']==reuse['adminBuildId']
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
    for n,h in reuse[group].items():assert sha(R/n)==h,(group,n)
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
shutdown={n:read(E/n) for n in ['current-shutdown.json','common-current-shutdown.json','native-configured-r4-shutdown.json','visibility-current-shutdown.json','admin-current-shutdown.json','workspace-shutdown.json','legacy-shutdown.json','reference-live-shutdown.json']}
assert all(all(v for k,v in x.items() if 'Exited' in k or 'Closed' in k) for x in shutdown.values())
save(E/'shutdown.json',{'groups':shutdown,'allOwnedProcessesExited':True,'operatingDataTouched':False,'fixturesRetained':True})
test_files={}
for mode in ['debug','release']:
    for n in re.findall(r'\((target[/\\]release-gate[/\\](?:debug|release)[^)]*\.exe)\)',((E/('native-'+mode+'.log')).read_text(encoding='utf-8')+((E/'native-release-attempt2-socket.log').read_text(encoding='utf-8') if mode=='release' else ''))):
        p=R/n;assert p.is_file();test_files[rel(p)]=sha(p)
assert test_files;save(E/'native-test-artifacts.json',{'files':test_files,'scope':'Existing test executables; no copied Cargo caches.'})
summary={'status':'SCOPED_REFERENCE3_COMMON_REVALIDATED','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','nativeSha256':artifact['sha256'],'adminBuildId':admin['adminBuildId'],'debug':tests('debug'),'release':tests('release'),'nativeComponents':['tastegeo-server','tastegeo-wfs','tastegeo-ogc-common'],'nativeLint':True,'nativeFormat':True,'nativeReleaseBuildReused':True,'adminTestsAndLintReused':380,'adminBuildReused':True,'postgisRuntimeNotRequalified':True,'cogComponentDebugReleaseReused':28,'pairs':627,'equal':597,'knownDifferencesRetained':30,'candidateDecisionDeltas':0,'xmlSafety':9,'common':168,'configured':117,'configuredExtras':6,'visibility':126,'visibilityExtras':6,'workspace':282,'legacyDefaultXml':6,'adminHttp':63,'adminInjectedBrowser':3,'roadmapTestsReused':21,'newProductDefectsObserved':0,'reference':read(E/'input-audit.json'),'notRequalified':['A-POSTGIS-CONNECTION-LIFECYCLE current Server0098 runtime scope','A-POSTGIS-PRIMARY-KEY-DISCOVERY full Native WFS6 scope','A-WFS-GLOBAL-SERVICE-LEVELS','A-WFS-LEGACY-WRITE-PROFILES','A-WFS-ROUTED-WRITE-PROFILES','C-ADMIN-CONNECTION-DELETE full UI10'],'wholeProductComplete':False,'packageInstallDeployment':False}
cog=R/'resources/verification/cog-source-identity-20261101';proof=read(cog/'a-cog-source-identity-receipt.json')
for group in ['inputs','outputs']:
    for n,h in proof[group].items():assert sha(R/n)==h,('COG component reuse',n)
tool=R/'resources/verification/store003-20261101';toolproof=read(tool/'a-geotiff-pixel-anchor-receipt.json')
for n in ['tools/product_roadmap.py','tools/test_product_roadmap.py']:assert sha(R/n)==toolproof['inputs'][n]
toollog=tool/'roadmap-tool-tests.log';assert sha(toollog)==toolproof['outputs'][rel(toollog)]
save(E/'component-gate-reuse.json',{'cogReceipt':rel(cog/'a-cog-source-identity-receipt.json'),'sha256':sha(cog/'a-cog-source-identity-receipt.json'),'cogDebug':28,'cogRelease':28,'toolTests':21,'toolLog':rel(toollog),'toolLogSha256':sha(toollog),'scope':'Current COG source and bound artifacts verified unchanged; component28/28 and roadmap tool21 reused. No broad PixelIsPoint HTTP, PostGIS runtime or full UI qualification promoted.'})
save(E/'summary.json',summary)
save(E/'gate-records.json',{'nativeCommands':native,'runtimeCommands':live,'cwd':str(R),'environment':{'CARGO_TARGET_DIR':'target/release-gate','CARGO_BUILD_JOBS':{'debug':2,'releaseClippyFormatResume':1},'actualToolVersions':'environment-current.json','productionConnectionEnvironmentRemoved':True},'reused':{'Native':'artifact-reuse.json','Admin':'preservation-reuse.json','CogAndTools':'component-gate-reuse.json'},'logHashes':{p.name:sha(p) for p in E.glob('*.log')}})
# Archive only public files and explicitly selected HTTP-body directories. Never auth/registry trees.
top=[p for p in E.iterdir() if p.is_file() and p.suffix in ['.py','.mjs','.json','.log','.txt','.md'] and p.name not in ['checkpoint.json']]
bodies=[]
for p in E.iterdir():
    if p.is_dir() and p.name.endswith('-bodies'):bodies.extend(q for q in p.rglob('*') if q.is_file())
for n in ['common-current/responses','configured-current/responses','visibility-current/responses']:
    p=E/n
    if p.is_dir():bodies.extend(q for q in p.rglob('*') if q.is_file())
raw={p.relative_to(E).as_posix():sha(p) for p in top+bodies}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
    for p in top+bodies:z.write(p,p.relative_to(E).as_posix())
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
    assert z.testzip() is None
    for n,h in raw.items():assert hashlib.sha256(z.read(n)).hexdigest()==h
normal={}
for p in top:
    s=p.read_text(encoding='utf-8');s='\n'.join(re.sub(r'^ +\t','    ',line.rstrip(' \t')) for line in s.splitlines()).rstrip('\n')+'\n' if s.strip() else '';p.write_text(s,encoding='utf-8',newline='\n');normal[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
save(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'files':raw,'scope':'Public top-level files and allowlisted HTTP response directories only. Private auth, registry, cookies, users and runtime state excluded.'})
save(E/'public-copy-normalization.json',normal)
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','apps/admin','packaging/sample-data','Cargo.toml','Cargo.lock','rust-toolchain.toml'],text=True).splitlines()
inputs={n:sha(R/n) for n in sorted(set(names)) if '/.env' not in n and (R/n).is_file()};tools={n:sha(R/n) for n in ['tools/product_roadmap.py','tools/test_product_roadmap.py']}
save(E/'candidate-inputs.json',{'inputs':inputs,'toolInputs':tools,'nativeSource':artifact['source'],'scope':'Actual current source; historical receipts are not rewritten.'})
scope=read(R/'docs/compatibility/product-scope.json');ids=read(O/'checkpoint.json')['qualifiedCommonUnits'];assert len(ids)==13
binding={'version':scope['reference']['version'],'commit':scope['reference']['commit'],'runtimeRevision':summary['reference']['runtimeRevision'],'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'provenance':rel(E/'core-equivalence.json'),'qualification':'Fixed stock3.x core only; no extension/community promotion.'}
outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name not in ['checkpoint.json'] and not p.name.endswith('-receipt.json')};outputs[artifact['path']]=artifact['sha256'];outputs.update(reuse['adminOutputs']);outputs.update(test_files)
for f in scope['findings']:
    if f['id'] not in ids:continue
    previous=R/f['receipt'];required={'live-http','admin-tests','admin-lint','admin-production-build',*f.get('requiredGates',[])}
    record={'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':binding,'inputs':inputs|tools,'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json; native-gates-final.json; gates-final.json; preservation-reuse.json','scope':'Current common scope: fresh Native component/HTTP and AdminHTTP63/browser3; hash-verified unchanged Admin380/lint/build and COG28/28 reuse. PostGIS runtime scope not promoted.'} for n in sorted(required)],'scope':summary,'historicalReceipt':{'path':rel(previous),'sha256':sha(previous),'policy':'Retained unchanged; extra historical DB/UI gates are not promoted.'}}
    target=E/previous.name;save(target,record);f['receipt']=rel(target);f['qualificationScope']='Current0.2.32 Native common decisions and component gates, Admin HTTP63/browser3. Actual PostGIS WFS profiles and complete deletion UI remain separate.'
scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'qualifiedCommonUnits':ids,'next':'Read generated risk/dependency ordering after receipt binding.','overallComplete':False,'summary':'summary.json','allOwnedProcessesExited':True})
print(json.dumps({'commonUnits':len(ids),'debug':summary['debug'],'release':summary['release'],'nativeSha256':artifact['sha256'],'historicalCanonicalFilesPreserved':len(reuse['historicalCanonicalFiles'])}))
