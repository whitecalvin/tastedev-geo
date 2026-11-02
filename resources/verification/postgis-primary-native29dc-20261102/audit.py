from pathlib import Path
import ast,hashlib,json,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
d=read(E/'a-postgis-primary-key-discovery-receipt.json');files=d['inputs']|d['outputs']
for n,h in files.items():assert sha(R/n)==h,n
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,n
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert set(z.namelist())==set(raw['entries'])
 for n,h in raw['entries'].items():assert hashlib.sha256(z.read(n)).hexdigest()==h,n
for n,x in raw['normalization'].items():assert sha(E/n)==x['reviewSha256'],n
for n,k in [('native-shutdown.json','ownedNativeExited'),('reference-live-shutdown.json','ownedReferenceExited'),('owned-shutdown.json','ownedPostgisStopped')]:assert read(E/n)[k]
result=read(E/'results.json');assert result['pass'] and result['equalFeaturePairs']==6 and result['anonymousDenialPairs']==3
assert read(E/'pg-proof.json')['dataUnchanged']
report=read(R/'docs/compatibility/product-roadmap.json');assert report['implementationUnits'][d['findingId']]['status']=='dev_verified_bound'
index=read(E/'documentation-index.json')
for n,h in index['documents'].items():assert sha(R/n)==h,n
assert sha(E/'RESULT.ko.md')==index['resultSha256']
snap=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snap['files'].items():assert sha(R/n)==h,n
for p in E.glob('*.py'):ast.parse(p.read_text(encoding='utf-8'))
for p in E.glob('*.json'):read(p)
x={'result':'PASS','receiptHashesChecked':len(files),'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'rawArchiveEntries':len(raw['entries']),'sourceSnapshotFiles':len(snap['files']),
 'freshWfsEqualPairs':6,'freshAnonymousDeniedPairs':3,'dataUnchanged':True,'allOwnedProcessesStopped':True,'newProductDefectsObserved':0,'nextExecutable':index['next'],'wholeProductComplete':False}
(E/'final-audit.json').write_text(json.dumps(x,indent=2)+'\n',encoding='utf-8',newline='\n');print(json.dumps(x),flush=True)
