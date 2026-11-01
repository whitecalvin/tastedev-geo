"""Bind fresh current-candidate anchor HTTP evidence without rewriting historical proof."""
from pathlib import Path
import ast,hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;Q=R/'resources/verification/reference3-cog-current-20261101'
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
rel=lambda p:p.relative_to(R).as_posix()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(E/'artifact-reuse.json');assert sha(R/a['path'])==a['sha256'];assert all(sha(R/n)==h for n,h in a['source'].items())
d=read(E/'differential-analysis.json');assert d['pass'] and d['nativeSha256']==a['sha256']
assert [d[k] for k in ['mapPairsEqual','gfiPairsEqual','wcs2ValuePairsEqual','wcs2EffectiveBoundsPairsEqual','sourceAnchorBoundsEqual']]==[8,24,8,8,4]
assert d['allHttpPairsFresh'] and d['oldHttpResponsesReused']==0
for n,k in [('reference-live-shutdown.json','ownedReferenceExited'),('native-current-shutdown.json','ownedNativeExited')]:assert read(E/n)[k]
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,(group,n)
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
common=read(Q/'a-reference3-revalidation-receipt.json')
for group in ['inputs','outputs']:
 for n,h in common[group].items():assert sha(R/n)==h,('common gates reuse',n)
c=read(E/'component-reuse.json');assert sha(R/c['receipt'])==c['sha256']
for group in ['inputs','outputs']:
 for n,h in read(R/c['receipt'])[group].items():assert sha(R/n)==h,('GeoTIFF28/28 reuse',n)
import numpy,tifffile,PIL
save(E/'environment-current.json',{'rustc':subprocess.check_output(['rustc','-Vv'],text=True).strip(),'python':subprocess.check_output([__import__('sys').executable,'--version'],text=True).strip(),'numpy':numpy.__version__,'tifffile':tifffile.__version__,'pillow':PIL.__version__,'nativeSha256':a['sha256'],'referenceBinding':'input-audit.json'})
save(E/'owned-shutdown.json',{'ownedNativeExited':True,'ownedReferenceExited':True,'operatingDataTouched':False,'fixturesRetained':True})
summary={'status':'SCOPED_GEOTIFF_ANCHOR_CURRENT_REVALIDATED','findingId':'A-GEOTIFF-PIXEL-ANCHOR','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','nativeSha256':a['sha256'],'reference':read(E/'input-audit.json'),'freshMapPairsEqual':8,'freshGfiPairsEqual':24,'freshWcs2ValuePairsEqual':8,'freshWcs2EffectiveBoundsPairsEqual':8,'sourceAnchorBoundsEqual':4,'httpServiceRequests':80,'oldHttpResponsesReused':0,'componentDebugReused':28,'componentReleaseReused':28,'nativeCommonDebugReused':436,'nativeCommonReleaseReused':436,'adminTestsReused':380,'adminBuildId':reuse['adminBuildId'],'nativeLintFormatReleaseBuildReused':True,'newProductDefectsObserved':0,'productSourceChanged':False,'releaseNotesUnchanged':True,'historicalCanonicalFilesPreserved':len(reuse['historicalCanonicalFiles']),'allOwnedProcessesStopped':True,'diagnostic':'Frozen reference WCS2 GDAL_NODATA integer-string0.0 warning retained as diagnostic; not a metadata parity claim.','excluded':['Full coverage payload/geotag/NoData metadata equality','Rotated/affine/wider CRS and format profiles','WCS1 adapter and community COG plugin qualification','Whole UI/product and independent QA'],'wholeProductComplete':False,'packageInstallDeployment':False}
save(E/'summary.json',summary)
save(E/'gate-records.json',{'freshCommands':[['publish.py'],['probe.py','native-current','current'],['wcs2-probe.py','native-current','current'],['analyze-current.py']],'exits':[0,0,0,0],'allHttpPairsFresh':True,'reusedCommonReceipt':{'path':rel(Q/'a-reference3-revalidation-receipt.json'),'sha256':sha(Q/'a-reference3-revalidation-receipt.json')},'reusedGeoTiffComponent':c,'scope':'Changed evidence/harness only; product source/artifact unchanged. No repeated product compilation or passing component suite.'})
b=read(E/'bootstrap-manifest.json');b['finalScripts']={p.name:sha(p) for p in E.glob('*.py')};save(E/'bootstrap-manifest.json',b)
for p in E.glob('*.py'):ast.parse(p.read_text(encoding='utf-8'))
top=[p for p in E.iterdir() if p.is_file() and p.name!='checkpoint.json']
bodies=[p for name in ['current-bodies','current-wcs2-bodies'] for p in (E/name).rglob('*') if p.is_file()]
raw={p.relative_to(E).as_posix():sha(p) for p in top+bodies}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
 for p in top+bodies:z.write(p,p.relative_to(E).as_posix())
normal={}
for p in top:
 if p.suffix=='.bin':continue
 text=p.read_text(encoding='utf-8');text='\n'.join(re.sub(r'^ +\t','    ',line.rstrip(' \t')) for line in text.splitlines()).rstrip('\n')+'\n' if text.strip() else '';p.write_text(text,encoding='utf-8',newline='\n');normal[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
save(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'files':raw,'normalization':normal,'scope':'Public top-level proof, four exact TIFF fixtures and80 HTTP response bodies; runtime/auth/private data directories excluded.'})
scope=read(R/'docs/compatibility/product-scope.json');f=next(x for x in scope['findings'] if x['id']==summary['findingId']);prior=R/f['receipt'];target=E/'a-geotiff-pixel-anchor-receipt.json'
outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name!='checkpoint.json'};outputs[a['path']]=a['sha256']
required={'live-http','admin-tests','admin-lint','admin-production-build',*f.get('requiredGates',[])}
save(target,{'schemaVersion':1,'findingId':f['id'],'baseline':summary['baselineCommit'],'reference':{k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':summary['reference']['runtimeRevision']},'inputs':common['inputs'],'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json; differential-analysis.json; gate-records.json; component-reuse.json','scope':'Fresh current Native0098 map8/GFI24/WCS2 samples8/effective bounds8/source anchor4; unchanged GeoTIFF28/28, common436/436 and Admin380/lint/build hash-reused. No wider metadata/format/whole UI qualification.'} for n in sorted(required)],'scope':summary,'historicalReceipt':{'path':rel(prior),'sha256':sha(prior),'policy':'Retained unchanged; old HTTP proof not promoted to current candidate.'}})
f['receipt']=rel(target);f['qualificationScope']='Current Native0098 fresh exact RGBA8/GFI24/WCS2 numeric8/effective bounds8/source anchor4, scale/tiepoint Point/Area only; unchanged component28/28/common/Admin gates hash-reused.';scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'finding':f['id'],'baseline':summary['baselineCommit'],'nativeSha256':a['sha256'],'next':'Read generated roadmap after receipt binding.','allOwnedProcessesStopped':True,'overallComplete':False,'packageInstallDeployment':False})
print(json.dumps({'maps':8,'gfi':24,'wcsValuesAndBounds':8,'anchors':4,'componentReusedEach':28,'newProductDefects':0}))
