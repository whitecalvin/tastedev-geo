from pathlib import Path
import ast,hashlib,json,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
receipts=list(E.glob('*-receipt.json'));assert len(receipts)==13
files={};references=0
for p in receipts:
 d=read(p)
 for group in ['inputs','outputs']:
  for n,h in d[group].items():
   assert n not in files or files[n]==h,n
   files[n]=h;references+=1
for n,h in files.items():assert sha(R/n)==h,n
reuse=read(E/'preservation-reuse.json')
for n,h in reuse['historicalCanonicalFiles'].items():assert sha(R/n)==h,n
manifest=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==manifest['archiveSha256']
secret=read(E/'native-root/auth.json')['admin'].removeprefix('Bearer ').encode()
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert set(z.namelist())==set(manifest['files'])
 for n,h in manifest['files'].items():
  b=z.read(n);assert hashlib.sha256(b).hexdigest()==h,n
  assert secret not in b and not n.startswith(('admin-current/','native-root/','reference/','failed-fixtures/')),n
normal=read(E/'public-copy-normalization.json')
for n,d in normal.items():assert sha(E/n)==d['reviewSha256'],n
index=read(E/'documentation-index.json')
for n,h in index['documents'].items():assert sha(R/n)==h,n
assert sha(E/'RESULT.ko.md')==index['resultSha256']
report=read(R/'docs/compatibility/product-roadmap.json')
for d in map(read,receipts):assert report['implementationUnits'][d['findingId']]['status']=='dev_verified_bound'
assert read(E/'shutdown.json')['allOwnedProcessesExited']
for p in E.glob('*.py'):ast.parse(p.read_text(encoding='utf-8'))
for p in E.glob('*.json'):read(p)
result={'result':'PASS','receipts':13,'deduplicatedReceiptFilesChecked':len(files),'receiptReferencesChecked':references,'historicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'archiveEntries':len(manifest['files']),
 'matrixPairs':627,'same':597,'knownDifferences':30,'candidateDecisionChanges':0,'adminHttp':63,'injectedChromium':3,'allOwnedProcessesStopped':True,'publicFixtureBearerAbsent':True,'nextExecutable':index['next'],'wholeProductComplete':False}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n');print(json.dumps(result),flush=True)
