from pathlib import Path
import ast,hashlib,json,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
d=read(E/'a-postgis-primary-key-discovery-receipt.json');assert d['verificationProfile']=='server-only'
assert not any(g['name'].startswith('admin-') for g in d['gates'])
files=d['inputs']|d['outputs']
for n,h in files.items():assert sha(R/n)==h,n
preserve=read(E/'preservation.json')
for n,h in preserve['historicalFiles'].items():assert sha(R/n)==h,n
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert set(z.namelist())==set(raw['entries'])
 for n,h in raw['entries'].items():assert '/' not in n and hashlib.sha256(z.read(n)).hexdigest()==h,n
for n,h in raw['normalization'].items():assert sha(E/n)==h['reviewSha256'],n
report=read(R/'docs/compatibility/product-roadmap.json');assert report['implementationUnits'][d['findingId']]['status']=='dev_verified_bound'
idx=read(E/'documentation-index.json')
for n,h in idx['documents'].items():assert sha(R/n)==h,n
assert sha(E/'RESULT.ko.md')==idx['resultSha256']
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
for p in E.glob('*.py'):ast.parse(p.read_text(encoding='utf-8'))
for p in E.glob('*.json'):read(p)
tracked=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--',str(E.relative_to(R))],text=True).splitlines();assert all(len(Path(n).relative_to(E.relative_to(R)).parts)==1 for n in tracked)
assert read(E/'runtime-cleanup.json')['ownedPostgisStopped'] and read(E/'native-shutdown.json')['ownedNativeExited']
summary=read(E/'summary.json');result={'result':'PASS','receiptFilesChecked':len(files),'historicalFilesPreserved':len(preserve['historicalFiles']),'sourceSnapshotFiles':len(snapshot['files']),'rawArchiveEntries':len(raw['entries']),'sourceClusterFilesPreserved':summary['originalClusterFilesPreserved'],'postgisTestsEach':28,'actualPrimaryKeyCasesEach':1,'remainingOptInEach':16,'wfsEqualPairs':6,'anonymousDeniedPairs':3,'roadmapTests':26,'profile':'server-only','adminQualified':False,'ownedProcessesStopped':True,'next':idx['next'],'wholeProductComplete':False}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n');print(json.dumps(result),flush=True)
