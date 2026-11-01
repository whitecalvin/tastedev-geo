"""Check current receipts and preservation without starting apps or tests."""
from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
summary=read(E/'summary.json');report=read(R/'docs/compatibility/product-roadmap.json');cp=read(E/'checkpoint.json');ids=cp['qualifiedCommonUnits'];assert len(ids)==13
hashes={}
for fid in ids:
 unit=report['implementationUnits'][fid];assert unit['status']=='dev_verified_bound',(fid,unit);receipt=read(R/unit['receipt']);assert receipt['findingId']==fid
 assert all(receipt['reference'][k]==report['reference'][k] for k in ['version','commit'])
 for group in ['inputs','outputs']:
  for n,h in receipt[group].items():
   if n in hashes:assert hashes[n]==h,n
   hashes[n]=h
for n,h in hashes.items():assert sha(R/n)==h,n
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,(group,n)
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
for n,h in report['inputs'].items():assert sha(R/n)==h,n
assert sha(R/report['candidate']['sourceSnapshot'])==report['candidate']['sourceSnapshotSha256']
assert report['implementationUnits']['A-COG-SOURCE-IDENTITY']['status']=='dev_verified_bound'
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert z.testzip() is None
 for n,h in raw['files'].items():assert hashlib.sha256(z.read(n)).hexdigest()==h,n
 assert not any('/auth' in n or '/credentials' in n or '/connections.json' in n or '/users.json' in n for n in z.namelist())
normal=read(E/'public-copy-normalization.json')
for n,x in normal.items():assert sha(E/n)==x['reviewSha256'],n
for n,x in read(E/'bootstrap-manifest.json')['scripts'].items():assert normal[n]['rawSha256']==x['currentSha256'],n
binding=read(E/'input-audit.json');base=R/'resources/verification/reference3-runtime-20261030'
for n,h in binding['libraries'].items():assert sha(base/'runtime'/n)==h,n
for n,h in binding['launcherInputs'].items():assert sha(Path(n))==h,n
assert sha(base/'launcher/ReferenceServer.class')==binding['launcherClassSha256']
idx=read(E/'documentation-index.json')
for n,h in idx['documents'].items():assert sha(R/n)==h,n
assert sha(E/'RESULT.ko.md')==idx['resultSha256']
next_unit=next(x['id'] for x in report['backlog'] if x['executable']);assert next_unit==idx['next']==cp['next']
paths=subprocess.check_output(['git','ls-files','--modified','--others','--exclude-standard'],text=True).splitlines();bad=[]
for n in paths:
 p=R/n
 if not p.is_file() or p.suffix=='.zip':continue
 try:text=p.read_text(encoding='utf-8')
 except UnicodeDecodeError:continue
 bad.extend((n,i) for i,line in enumerate(text.splitlines(),1) if line.endswith((' ','\t')) or re.match(r'^ +\t',line))
assert not bad,bad[:12]
public=[n for n in paths if n.startswith(E.relative_to(R).as_posix()+'/')];assert not any('/reference/' in n or '/admin-current/' in n or '/native-root/' in n or '/private/' in n for n in public)
result={'result':'PASS','baselineCommit':summary['baselineCommit'],'nativeSha256':summary['nativeSha256'],'newCommonUnits':13,'allCurrentlyBoundUnits':sum(v['status']=='dev_verified_bound' for v in report['implementationUnits'].values()),'uniqueReceiptHashesChecked':len(hashes),'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'sourceSnapshotFiles':len(snapshot['files']),'samples':sum(n.startswith('packaging/sample-data/') for n in snapshot['files']),'rawArchiveEntries':len(raw['files']),'nextExecutable':next_unit,'ownedProcessesStopped':read(E/'shutdown.json')['allOwnedProcessesExited'],'newProductDefectsObserved':0,'cogComponentDebugReleaseReused':28,'postgisRuntimeRequalified':False,'pixelAnchorWholeHttpRuntimeRequalified':False,'releaseNotesUnchanged':True,'wholeProductComplete':False,'packageInstallDeployment':False,'statusDocumentHashes':idx['documents']}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');print(json.dumps(result))
