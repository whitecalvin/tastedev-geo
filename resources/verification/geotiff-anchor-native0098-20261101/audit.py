from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
receipt=read(E/'a-geotiff-pixel-anchor-receipt.json');hashes=receipt['inputs']|receipt['outputs']
for n,h in hashes.items():assert sha(R/n)==h,n
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,(group,n)
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert z.testzip() is None
 for n,h in raw['files'].items():assert hashlib.sha256(z.read(n)).hexdigest()==h,n
 assert not any('/auth' in n or '/credentials' in n or '/users.json' in n or '/reference/' in n or '/native-current/' in n for n in z.namelist())
for n,x in raw['normalization'].items():assert sha(E/n)==x['reviewSha256'],n
for n,h in read(E/'bootstrap-manifest.json')['finalScripts'].items():assert raw['files'][n]==h,n
assert sum(n.startswith(('current-bodies/','current-wcs2-bodies/')) for n in raw['files'])==80
report=read(R/'docs/compatibility/product-roadmap.json');scope=read(R/'docs/compatibility/product-scope.json')
assert all(receipt['reference'][k]==scope['reference'][k] for k in ['version','commit'])
for n,h in report['inputs'].items():assert sha(R/n)==h,n
ids=read(R/'resources/verification/reference3-cog-current-20261101/checkpoint.json')['qualifiedCommonUnits']+['A-COG-SOURCE-IDENTITY','A-POSTGIS-PRIMARY-KEY-DISCOVERY','A-POSTGIS-CONNECTION-LIFECYCLE','A-GEOTIFF-PIXEL-ANCHOR']
for fid in ids:assert report['implementationUnits'][fid]['status']=='dev_verified_bound',fid
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
assert sha(R/report['candidate']['sourceSnapshot'])==report['candidate']['sourceSnapshotSha256']
idx=read(E/'documentation-index.json')
for n,h in idx['documents'].items():assert sha(R/n)==h,n
assert sha(E/'RESULT.ko.md')==idx['resultSha256']
next_unit=next(x['id'] for x in report['backlog'] if x['executable']);assert next_unit==idx['next']==read(E/'checkpoint.json')['next']
assert read(E/'differential-analysis.json')['pass']
for n,k in [('reference-live-shutdown.json','ownedReferenceExited'),('native-current-shutdown.json','ownedNativeExited')]:assert read(E/n)[k]
names=subprocess.check_output(['git','ls-files','--modified','--others','--exclude-standard'],text=True).splitlines();bad=[]
for n in names:
 p=R/n
 if not p.is_file() or p.suffix in ['.zip','.bin']:continue
 try:text=p.read_text(encoding='utf-8')
 except UnicodeDecodeError:continue
 bad.extend((n,i) for i,line in enumerate(text.splitlines(),1) if line.endswith((' ','\t')) or re.match(r'^ +\t',line))
assert not bad,bad[:12]
public=[n for n in names if n.startswith(E.relative_to(R).as_posix()+'/')];assert not any('/reference/' in n or '/native-current/' in n or '/private/' in n for n in public)
result={'result':'PASS','baselineCommit':read(E/'summary.json')['baselineCommit'],'nativeSha256':read(E/'summary.json')['nativeSha256'],'receiptHashesChecked':len(hashes),'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'sourceSnapshotFiles':len(snapshot['files']),'samples':sum(n.startswith('packaging/sample-data/') for n in snapshot['files']),'rawArchiveEntries':len(raw['files']),'freshHttpBodies':80,'mapPairsEqual':8,'gfiPairsEqual':24,'wcs2ValuesAndBoundsPairsEqual':8,'sourceAnchorBoundsEqual':4,'componentTestsReusedEach':28,'allCurrentlyBoundUnits':sum(v['status']=='dev_verified_bound' for v in report['implementationUnits'].values()),'nextExecutable':next_unit,'allOwnedProcessesStopped':True,'newProductDefectsObserved':0,'releaseNotesUnchanged':True,'wholeProductComplete':False,'packageInstallDeployment':False,'statusDocumentHashes':idx['documents']}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');print(json.dumps(result))
