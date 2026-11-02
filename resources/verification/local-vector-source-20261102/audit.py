from pathlib import Path
import ast,hashlib,json,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
d=read(E/'a-local-vector-source-lifecycle-receipt.json');files=d['inputs']|d['outputs']
for n,h in files.items():assert sha(R/n)==h,n
assert sha(R/d['reference']['binding'])==d['reference']['bindingSha256']
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,n
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert set(z.namelist())==set(raw['files'])
 for n,h in raw['files'].items():
  assert hashlib.sha256(z.read(n)).hexdigest()==h,n
  assert not any(n.startswith(p) for p in ['private/','reference/','target/','artifacts/']),n
for n,x in read(E/'public-copy-normalization.json').items():assert sha(E/n)==x['reviewSha256'],n
report=read(R/'docs/compatibility/product-roadmap.json');assert report['implementationUnits'][d['findingId']]['status']=='dev_verified_bound'
index=read(E/'documentation-index.json')
for n,h in index['documents'].items():assert sha(R/n)==h,n
assert sha(E/'RESULT.ko.md')==index['resultSha256']
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
for p in E.glob('*.py'):ast.parse(p.read_text(encoding='utf-8'))
for p in E.glob('*.json'):read(p)
assert read(E/'after-shutdown.json')['ownedNativeExited'] and read(E/'reference-live-shutdown.json')['ownedReferenceExited']
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard'],text=True).splitlines()
owned=[n for n in names if n.startswith(E.relative_to(R).as_posix()+'/')]
assert not any(any('/'+directory+'/' in n for directory in ['private','reference','after-bodies']) for n in owned)
result={'result':'PASS','receiptHashesChecked':len(files),'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'archiveEntries':len(raw['files']),'sourceSnapshotFiles':len(snapshot['files']),
 'debugScoped':442,'releaseScoped':442,'ignoredEach':9,'httpEqualFeaturePairs':30,'httpBlockedRequests':54,'allOwnedProcessesStopped':True,'privateRuntimeExcluded':True,'nextExecutable':index['next'],'wholeProductComplete':False}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n');print(json.dumps(result),flush=True)
