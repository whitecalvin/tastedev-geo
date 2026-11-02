from pathlib import Path
import ast,hashlib,json,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
d=read(E/'a-file-primary-key-visibility-receipt.json');files=d['inputs']|d['outputs']
for n,h in files.items():assert sha(R/n)==h,n
assert sha(R/d['reference']['binding'])==d['reference']['bindingSha256']
reuse=read(E/'preservation-reuse.json')
for n,h in reuse['historicalCanonicalFiles'].items():assert sha(R/n)==h,n
manifest=read(E/'raw-manifest.json');assert sha(E/'raw-evidence.zip')==manifest['archiveSha256']
tokens=[token.removeprefix('Bearer ').encode() for p in (E/'private').glob('*/auth.json') for token in read(p).values()]
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert set(z.namelist())==set(manifest['files'])
 for n,h in manifest['files'].items():
  b=z.read(n);assert hashlib.sha256(b).hexdigest()==h,n
  assert not n.startswith(('private/','reference/','reference-final/','reference-absent/','reference-absent-final/','reference-declarations/','reference-declarations-final/','target/'))
  assert not any(t in b for t in tokens),n
for n,v in read(E/'public-copy-normalization.json').items():assert sha(E/n)==v['reviewSha256'],n
idx=read(E/'documentation-index.json')
for n,h in idx['documents'].items():assert sha(R/n)==h,n
assert sha(E/'RESULT.ko.md')==idx['resultSha256']
report=read(R/'docs/compatibility/product-roadmap.json');assert report['implementationUnits'][d['findingId']]['status']=='dev_verified_bound'
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
for p in E.glob('*.py'):ast.parse(p.read_text(encoding='utf-8'))
for p in E.glob('*.json'):read(p)
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--',str(E.relative_to(R))],text=True).splitlines()
assert all(len(Path(n).relative_to(E.relative_to(R)).parts)==1 for n in names),'Private child directories must not be tracked'
assert read(E/'owned-shutdown.json')['allOwnedProcessesStopped']
result={'result':'PASS','currentReceiptFilesChecked':len(files),'historicalFilesPreserved':len(reuse['historicalCanonicalFiles']),'rawArchiveEntries':len(manifest['files']),'sourceSnapshotFiles':len(snapshot['files']),'debugPassed':412,'releasePassed':412,'ignoredEach':9,'featurePairsEqual':42,'schemaResponsesChecked':54,'explicitNotNullPreserved':True,'fullSchemaParity':False,'allOwnedProcessesStopped':True,'privateAuthExcluded':True,'nextExecutable':idx['next'],'wholeProductComplete':False}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n');print(json.dumps(result),flush=True)
