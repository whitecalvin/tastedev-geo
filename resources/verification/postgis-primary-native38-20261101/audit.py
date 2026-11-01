from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
receipt=read(E/'a-postgis-primary-key-discovery-receipt.json');hashes=receipt['inputs']|receipt['outputs']
for n,h in hashes.items():assert sha(R/n)==h,n
scope=read(R/'docs/compatibility/product-scope.json');assert all(receipt['reference'][k]==scope['reference'][k] for k in ['version','commit']);assert sha(R/receipt['reference']['binding'])==receipt['reference']['bindingSha256']
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
    for n,h in reuse[group].items():assert sha(R/n)==h,n
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
    assert z.testzip() is None
    for n,h in raw['entries'].items():assert hashlib.sha256(z.read(n)).hexdigest()==h,n
for n,x in raw['normalization'].items():assert sha(E/n)==x['reviewSha256'],n
result=read(E/'results.json');assert result['pass'] and result['equalFeaturePairs']==6 and result['anonymousDenialPairs']==3
for c in result['cases']:
    if c.get('equal'):assert c['products']['native']['features']==c['products']['reference']['features'] and c['products']['native']['metadata']==c['products']['reference']['metadata']
    else:assert c['denied'] and c['sameStatus'] and all(x['status']==401 for x in c['products'].values())
assert read(E/'pg-proof.json')['dataUnchanged']
for n,k in [('owned-shutdown.json','ownedPostgisStopped'),('native-shutdown.json','ownedNativeExited'),('reference-live-shutdown.json','ownedReferenceExited')]:assert read(E/n)[k]
report=read(R/'docs/compatibility/product-roadmap.json');assert report['implementationUnits']['A-POSTGIS-PRIMARY-KEY-DISCOVERY']['status']=='dev_verified_bound'
for fid in read(R/'resources/verification/reference3-raster-current-20261101/checkpoint.json')['qualifiedCommonUnits']:assert report['implementationUnits'][fid]['status']=='dev_verified_bound'
assert report['implementationUnits']['A-GEOTIFF-PIXEL-ANCHOR']['status']=='dev_verified_bound'
assert not read(E/'summary.json')['postgisLifecycleCurrentCandidateRequalified']
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
next_unit=next(x['id'] for x in report['backlog'] if x['executable']);assert read(E/'checkpoint.json')['next']==next_unit
names=subprocess.check_output(['git','ls-files','--modified','--others','--exclude-standard'],text=True).splitlines();bad=[]
for n in names:
    p=R/n
    if not p.is_file() or p.suffix in ['.zip','.bin']:continue
    try:s=p.read_text(encoding='utf-8')
    except UnicodeDecodeError:continue
    bad.extend((n,i) for i,line in enumerate(s.splitlines(),1) if line.endswith((' ','\t')) or re.match(r'^ +\t',line))
assert not bad,bad[:12]
public=[n for n in names if n.startswith(E.relative_to(R).as_posix()+'/')];assert not any('/private/' in n or '/reference/' in n for n in public)
x={'result':'PASS','baselineCommit':read(E/'summary.json')['baselineCommit'],'receiptHashesChecked':len(hashes),'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'rawArchiveEntries':len(raw['entries']),'sourceSnapshotFiles':len(snapshot['files']),'samples':sum(n.startswith('packaging/sample-data/') for n in snapshot['files']),'freshWfsEqualPairs':6,'freshAnonymousDeniedPairs':3,'allCurrentlyBoundUnits':sum(v['status']=='dev_verified_bound' for v in report['implementationUnits'].values()),'nextExecutable':next_unit,'dataUnchanged':True,'allOwnedProcessesStopped':True,'newProductDefectsObserved':0,'releaseNotesUnchanged':True,'wholeProductComplete':False,'packageInstallDeployment':False,'statusDocumentHashes':{n:sha(R/n) for n in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']}}
(E/'final-audit.json').write_text(json.dumps(x,indent=2)+'\n',encoding='utf-8');print(json.dumps(x))
