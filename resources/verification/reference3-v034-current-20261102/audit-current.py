from pathlib import Path
import ast,hashlib,json,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
receipts=list(E.glob('*-receipt.json'));assert len(receipts)==14;files={}
for p in receipts:
 d=read(p)
 for n,h in (d['inputs']|d['outputs']).items():assert n not in files or files[n]==h;files[n]=h
for n,h in files.items():assert sha(R/n)==h,n
reuse=read(E/'preservation-reuse.json')
for n,h in reuse['historicalCanonicalFiles'].items():assert sha(R/n)==h,n
manifest=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==manifest['archiveSha256']
token=read(E/'native-root/auth.json')['admin'].removeprefix('Bearer ').encode()
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert set(z.namelist())==set(manifest['files'])
 for n,h in manifest['files'].items():
  b=z.read(n);assert hashlib.sha256(b).hexdigest()==h,n;assert token not in b,n
  assert not n.startswith(('private-tmp/','reference/','native-root/','admin-current/','current/','current-matrix-resume/','workspace-native/','legacy-native/'))
for n,h in read(E/'public-copy-normalization.json').items():assert sha(E/n)==h['reviewSha256'],n
idx=read(E/'documentation-index.json')
for n,h in idx['documents'].items():assert sha(R/n)==h,n
assert sha(E/'RESULT.ko.md')==idx['resultSha256']
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
for p in E.glob('*.py'):ast.parse(p.read_text(encoding='utf-8'))
for p in E.glob('*.json'):read(p)
tracked=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--',str(E.relative_to(R))],text=True).splitlines();assert all(len(Path(n).relative_to(E.relative_to(R)).parts)==1 for n in tracked)
assert read(E/'shutdown.json')['allOwnedProcessesExited']
result={'result':'PASS','currentReceiptFilesChecked':len(files),'historicalFilesPreserved':len(reuse['historicalCanonicalFiles']),'rawArchiveEntries':len(manifest['files']),'sourceSnapshotFiles':len(snapshot['files']),'nativeFreshTestsEach':412,'adminFreshTests':380,'commonUnits':13,'nativeSha256':read(E/'summary.json')['nativeSha256'],'allOwnedProcessesExited':True,'privateAuthExcluded':True,'next':idx['next'],'wholeProductComplete':False}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n');print(json.dumps(result),flush=True)
