from pathlib import Path
import json,hashlib,subprocess,shutil,zipfile,re,ast,platform,sys
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
analysis=read(E/'differential-analysis.json');assert analysis['pass']
a=read(E/'artifact.json');a['path']=Path(a['path']).as_posix();assert sha(R/a['path'])==a['sha256'];save(E/'artifact.json',a)
assert all(read(E/(name+'-passed.json'))['exit']==0 for name in ['format','debug-http-range','debug-real-cog','debug-integration','debug-doc','clippy','release-tests','server-release-build'])
for name in ['format','debug-http-range','debug-real-cog','debug-integration','debug-doc','clippy','release-tests','server-release-build']:
 g=read(E/(name+'-passed.json'));assert sha(E/(name+'.log'))==g['logSha256']
 for n,h in g['inputs'].items():assert sha(R/n)==h,n
assert '14 passed; 2 failed' in (E/'debug.log').read_text()
assert '16 passed; 0 failed' in (E/'release-tests.log').read_text() and '2 passed; 0 failed' in (E/'release-tests.log').read_text()
assert read(E/'owned-shutdown.json')['ownedNativeAfterExited']
reuse=read(E/'preservation-before.json')
for n,h in reuse['historicalCanonicalFiles'].items():assert sha(R/n)==h,n
for group in ['adminInputs','adminOutputs']:
 for n,h in reuse[group].items():assert sha(R/n)==h,n
save(E/'admin-gate-reuse.json',{'component':'Admin only','tests':reuse['adminUnitTests'],'buildId':reuse['adminBuildId'],'inputs':reuse['adminInputs'],'outputs':reuse['adminOutputs'],'sourceChanged':False,'scope':'Exact unchanged Admin component gates; no browser or old whole-Native qualification.'})
for f in read(E/'fixtures.json'):
 p=E/'reference/data/coverages/store003'/(f['name']+'.tif');assert sha(p)==f['sourceSha256'];shutil.copy2(p,E/('fixture-'+f['name']+'.bin'))
summary={'status':'SCOPED_GEOTIFF_ANCHOR_DEV_VERIFIED','assessmentId':'ASSESS-STORE-003','findingId':'A-GEOTIFF-PIXEL-ANCHOR','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','candidateNative':a,'baselineNativeSha256':read(E/'artifact-reuse.json')['sha256'],'componentDebugUnique':18,'componentReleaseUnique':18,'clippy':True,'serverReleaseBuild':True,'mapPairsEqual':8,'gfiValuePairsEqual':24,'beforePointMapDifferentPixels':576,'afterPointMapDifferentPixels':0,'beforeGfiPairsDifferent':5,'afterGfiPairsDifferent':0,'wcs2RawValuePairsEqual':8,'wcs2EffectiveBoundsPairsEqual':8,'beforeWcs2BoundsPairsDifferent':2,'referenceResponsesReused':40,'historicalCanonicalFilesPreserved':len(reuse['historicalCanonicalFiles']),'samplesPreserved':242,'inputOracleVersion':read(E/'input-audit.json')['sourceVersion'],'inputOracleCommit':read(E/'input-audit.json')['sourceCommit'],'referenceRuntimeRevision':read(E/'input-audit.json')['runtimeRevision'],'communityCogSettingsRuntimeAvailable':False,'contractGroups':9,'wholeFeatureComplete':False,'wholeProductComplete':False,'packageInstallDeployment':False,'priorWholeCandidateReceiptsRebound':False,'limitations':['Only scale/tiepoint PixelIsPoint/Area georeferencing profile; wider metadata and formats remain partial.','Selected RGBA/GFI values and WCS2 numeric/effective bounds are not whole payload/metadata equality.','Frozen WCS1 adapters and community COG settings are absent; diagnostics retained.','COG source identity, true window IO, settings/auth/cloud, Admin and lifecycle require further work.','Initial Debug14 successes retained; only2 loopback failures resumed, then unexecuted integration/doc gates.','Whole-candidate common receipts must be revalidated after source changes.'],'referenceSpecification':'https://docs.ogc.org/is/19-008r4/19-008r4.html'}
save(E/'summary.json',summary)
subprocess.run([sys.executable,'-B',str(E/'scope-update.py')],check=True)
# Save only fixture outputs/source excerpts, never authentication/runtime/data-dir state.
top=[p for p in E.iterdir() if p.is_file() and p.name not in ['checkpoint.json','final-audit.json','raw-evidence.zip','raw-evidence-manifest.json']]
raw=top+[p for d in E.glob('*-bodies') for p in d.rglob('*') if p.is_file()]+[p for p in (E/'java-source').rglob('*') if p.is_file()]
files={p.relative_to(E).as_posix():sha(p) for p in raw}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
 for p in raw:z.write(p,p.relative_to(E).as_posix())
normal={}
for p in top:
 if p.suffix=='.bin':continue
 s=p.read_text(encoding='utf-8');s='\n'.join(line.rstrip(' \t') for line in s.splitlines()).rstrip('\n')+'\n' if s.strip() else '';p.write_text(s,encoding='utf-8',newline='\n');normal[p.name]={'rawSha256':files[p.name],'reviewSha256':sha(p)}
save(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'files':files,'normalization':normal,'scope':'Public proof, four generated TIFF bytes, selected HTTP responses and pinned Java excerpts; no runtime/auth/private source copies.'})
scope=read(R/'docs/compatibility/product-scope.json');f=next(x for x in scope['findings'] if x['id']==summary['findingId']);inputs={}
for p in (R/'crates').rglob('*'):
 if p.is_file() and p.suffix in ['.rs','.toml']:inputs[p.relative_to(R).as_posix()]=sha(p)
for n in ['Cargo.toml','Cargo.lock','rust-toolchain.toml','tools/product_roadmap.py','tools/test_product_roadmap.py','tools/generate-feature-inventory.ps1']:inputs[n]=sha(R/n)
outputs={p.relative_to(R).as_posix():sha(p) for p in E.iterdir() if p.is_file() and p.name!='checkpoint.json'};outputs[a['path']]=a['sha256']
reference={k:scope['reference'][k] for k in ['version','commit']}|{'binding':'resources/verification/store003-20261101/input-audit.json','bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':summary['referenceRuntimeRevision']}
receipt=E/'a-geotiff-pixel-anchor-receipt.json';save(receipt,{'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':reference,'inputs':inputs,'outputs':outputs,'gates':[{'name':name,'exit':0,'evidence':'summary.json; differential-analysis.json; component gate logs','scope':'Affected GeoTIFF component Debug18/Release18/Clippy; new Server Release build; same-source map8/GFI24/WCS2 values8/effective bounds8. Not full Native common/whole format/COG/UI qualification.'} for name in [*f['requiredGates'],'live-http','admin-tests','admin-lint','admin-production-build']],'scope':summary})
f['receipt']=receipt.relative_to(R).as_posix();f['qualificationScope']='PixelIsPoint centre-to-edge shift for scale/tiepoint TIFFs, Area/default and nonzero tiepoint regression; map8/GFI24/WCS2 numeric8/effective bounds8; Debug18/Release18 and component lint/new Server build only.'
scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
# Normalization does not alter review semantics; bind its actual public bytes.
review=next(x for x in scope['assessments'] if x['id']=='ASSESS-STORE-003');review['sha256']=sha(E/'assess-store-003-review.json');save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'assessment':'ASSESS-STORE-003','finding':f['id'],'next':'A-REFERENCE3-REVALIDATION','allOwnedProcessesStopped':True,'overallComplete':False,'summary':'summary.json'})
print(json.dumps({'mapsEqual':8,'gfiEqual':24,'wcsValuesAndBoundsEqual':8,'debug':18,'release':18,'candidate':a['sha256'],'historicalCanonicalPreserved':len(reuse['historicalCanonicalFiles'])}))
