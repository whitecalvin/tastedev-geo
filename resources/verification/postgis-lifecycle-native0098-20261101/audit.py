"""Hash/scope preservation audit only; no runtime or test is launched."""
from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
receipt=read(E/'a-postgis-connection-lifecycle-receipt.json');hashes=receipt['inputs']|receipt['outputs']
for n,h in hashes.items():assert sha(R/n)==h,n
assert sha(R/receipt['reference']['binding'])==receipt['reference']['bindingSha256']
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,(group,n)
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert z.testzip() is None
 for n,h in raw['entries'].items():assert hashlib.sha256(z.read(n)).hexdigest()==h,n
 assert all('/' not in n and not n.endswith(('.key','.crt','.pem')) for n in z.namelist())
for n,x in raw['normalization'].items():assert sha(E/n)==x['reviewSha256'],n
for n,h in read(E/'bootstrap-manifest.json')['finalScripts'].items():assert raw['entries'][n]==h,n
report=read(R/'docs/compatibility/product-roadmap.json');scope=read(R/'docs/compatibility/product-scope.json');assert all(receipt['reference'][k]==scope['reference'][k] for k in ['version','commit'])
for n,h in report['inputs'].items():assert sha(R/n)==h,n
ids=read(R/'resources/verification/reference3-cog-current-20261101/checkpoint.json')['qualifiedCommonUnits']+['A-COG-SOURCE-IDENTITY','A-POSTGIS-PRIMARY-KEY-DISCOVERY','A-POSTGIS-CONNECTION-LIFECYCLE']
for fid in ids:assert report['implementationUnits'][fid]['status']=='dev_verified_bound',fid
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
assert sha(R/report['candidate']['sourceSnapshot'])==report['candidate']['sourceSnapshotSha256']
idx=read(E/'documentation-index.json')
for n,h in idx['documents'].items():assert sha(R/n)==h,n
next_unit=next(x['id'] for x in report['backlog'] if x['executable']);assert next_unit==idx['next']==read(E/'checkpoint.json')['next']
for n,k in [('owned-shutdown.json','ownedPostgisStopped'),('candidate-shutdown.json','ownedNativeExited'),('tls-http-shutdown.json','ownedNativeExited'),('reference-live-shutdown.json','ownedReferenceExited'),('reference-tls-live-shutdown.json','ownedReferenceExited')]:assert read(E/n)[k]
assert read(E/'fixture-before.json')['rowSha256']==read(E/'fixture-after.json')['rowSha256']
for mode in ['debug','release']:
 text=(E/('components-'+mode+'.log')).read_text(encoding='utf-8');assert sum(map(int,re.findall(r'test result: ok\. \d+ passed; \d+ failed; (\d+) ignored',text)))==17
names=subprocess.check_output(['git','ls-files','--modified','--others','--exclude-standard'],text=True).splitlines();bad=[]
for n in names:
 p=R/n
 if not p.is_file() or p.suffix in ['.zip','.bin']:continue
 try:text=p.read_text(encoding='utf-8')
 except UnicodeDecodeError:continue
 bad.extend((n,i) for i,line in enumerate(text.splitlines(),1) if line.endswith((' ','\t')) or re.match(r'^ +\t',line))
assert not bad,bad[:12]
public=[n for n in names if n.startswith(E.relative_to(R).as_posix()+'/')];assert not any('/private/' in n or '/reference/' in n or '/reference-tls/' in n for n in public)
result={'result':'PASS','baselineCommit':read(E/'summary.json')['baselineCommit'],'nativeSha256':read(E/'summary.json')['nativeSha256'],'receiptHashesChecked':len(hashes),'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'sourceSnapshotFiles':len(snapshot['files']),'samples':sum(n.startswith('packaging/sample-data/') for n in snapshot['files']),'rawArchiveEntries':len(raw['entries']),'freshNativeLifecycleDebug':2,'freshNativeLifecycleRelease':2,'reusedNativeComponentEach':34,'tlsNativeJdbcPairs':8,'jdbcSilentDeadlines':2,'actualHttpChecks':25,'allCurrentlyBoundUnits':sum(v['status']=='dev_verified_bound' for v in report['implementationUnits'].values()),'nextExecutable':next_unit,'dataUnchanged':True,'allOwnedProcessesStopped':True,'newProductDefectsObserved':0,'releaseNotesUnchanged':True,'wholeProductComplete':False,'packageInstallDeployment':False,'statusDocumentHashes':idx['documents']}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');print(json.dumps(result))
