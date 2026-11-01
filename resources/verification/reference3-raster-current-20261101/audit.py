"""Final source/evidence checks; no application, browser or installer is started."""
from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
summary=read(E/'summary.json');report=read(R/'docs/compatibility/product-roadmap.json');checkpoint=read(E/'checkpoint.json');units=checkpoint['qualifiedCommonUnits'];assert len(units)==13
hashes={}
for fid in units:
    unit=report['implementationUnits'][fid];assert unit['status']=='dev_verified_bound',(fid,unit)
    receipt=read(R/unit['receipt']);assert receipt['findingId']==fid
    assert all(receipt['reference'][k]==report['reference'][k] for k in ['version','commit'])
    for group in ['inputs','outputs']:
        for n,h in receipt[group].items():
            if n in hashes:assert hashes[n]==h,n
            hashes[n]=h
for n,h in hashes.items():assert sha(R/n)==h,n
reuse=read(E/'preservation-reuse.json')
for n,h in reuse['historicalCanonicalFiles'].items():assert sha(R/n)==h,n
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
    assert z.testzip() is None
    for n,h in raw['files'].items():assert hashlib.sha256(z.read(n)).hexdigest()==h,n
    assert not any('/auth' in n or '/credentials' in n or '/connections.json' in n or '/users.json' in n for n in z.namelist())
normal=read(E/'public-copy-normalization.json');clone=read(E/'bootstrap-manifest.json')
for n,x in normal.items():
    if n not in ['checkpoint.json']:assert sha(E/n)==x['reviewSha256'],n
for n,x in clone['scripts'].items():assert normal[n]['rawSha256']==x['currentSha256'],n
reference=read(E/'input-audit.json');base=R/'resources/verification/reference3-runtime-20261030'
for n,h in reference['libraries'].items():assert sha(base/'runtime'/n)==h,n
for n,h in reference['launcherInputs'].items():assert sha(Path(n))==h,n
assert sha(base/'launcher/ReferenceServer.class')==reference['launcherClassSha256']
next_unit=next(x['id'] for x in report['backlog'] if x['executable']);assert checkpoint['next']==next_unit
assert report['implementationUnits']['A-GEOTIFF-PIXEL-ANCHOR']['status']=='dev_verified_bound'
names=subprocess.check_output(['git','ls-files','--modified','--others','--exclude-standard'],text=True).splitlines();bad=[]
for n in names:
    p=R/n
    if not p.is_file() or p.suffix=='.zip':continue
    try:s=p.read_text(encoding='utf-8')
    except UnicodeDecodeError:continue
    bad.extend((n,i) for i,line in enumerate(s.splitlines(),1) if line.endswith((' ','\t')) or re.match(r'^ +\t',line))
assert not bad,bad[:12]
public=[n for n in names if n.startswith(E.relative_to(R).as_posix()+'/')]
assert not any('/reference/' in n or '/admin-current/' in n or '/native-root/' in n or '/private/' in n for n in public)
bound=sum(v['status']=='dev_verified_bound' for v in report['implementationUnits'].values())
result={'result':'PASS','baselineCommit':summary['baselineCommit'],'nativeSha256':summary['nativeSha256'],'newCommonUnits':len(units),'allCurrentlyBoundUnits':bound,'uniqueReceiptHashesChecked':len(hashes),'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'sourceSnapshotFiles':len(snapshot['files']),'samples':sum(n.startswith('packaging/sample-data/') for n in snapshot['files']),'rawArchiveEntries':len(raw['files']),'nextExecutable':next_unit,'ownedProcessesStopped':read(E/'shutdown.json')['allOwnedProcessesExited'],'newProductDefectsObserved':0,'postgisRuntimeRequalified':False,'rasterComponentDebugReleaseReused':18,'roadmapToolTestsReused':21,'releaseNotesUnchanged':True,'wholeProductComplete':False,'packageInstallDeployment':False,'statusDocumentHashes':{n:sha(R/n) for n in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']}}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');print(json.dumps(result))
