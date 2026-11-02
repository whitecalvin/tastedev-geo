from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
receipt=read(E/'a-wfs-routed-write-profiles-receipt.json');all_hashes=receipt['inputs']|receipt['outputs']
for n,h in all_hashes.items():assert sha(R/n)==h,n
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
    for n,h in reuse[group].items():assert sha(R/n)==h,n
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
    assert z.testzip() is None
    for n,h in raw['files'].items():assert hashlib.sha256(z.read(n)).hexdigest()==h,n
    assert not any('/auth.json' in n or '/private/' in n or '/credentials' in n for n in z.namelist())
    auth_values=[v.removeprefix('Bearer ').encode() for state in ['native-write-current','native-primary-recovery','native-multi-recovery'] for v in read(E/state/'auth.json').values()]
    assert not any(value in z.read(n) for n in z.namelist() for value in auth_values)
for n,x in raw['normalization'].items():assert sha(E/n)==x['reviewSha256'],n
for n,x in read(E/'response-redaction.json')['files'].items():
    assert n=='checkpoint.json' or sha(E/n)==raw['normalization'].get(n,{}).get('reviewSha256',x['publicSha256']);assert sha(E/'private/original-public'/n)==x['originalSha256']
assert read(E/'owned-shutdown.json')['ownedNativeExited'] and read(E/'owned-shutdown.json')['ownedReferenceExited'] and read(E/'owned-shutdown.json')['ownedPostgisStopped']
assert all(read(E/(state+'-shutdown.json'))['ownedNativeExited'] for state in ['native-primary-recovery','native-multi-recovery'])
report=read(R/'docs/compatibility/product-roadmap.json');unit=report['implementationUnits']['A-WFS-ROUTED-WRITE-PROFILES'];assert unit['status']=='dev_verified_bound',unit
for name in ['A-WFS-LEGACY-WRITE-PROFILES','A-WFS-GLOBAL-SERVICE-LEVELS','A-POSTGIS-CONNECTION-LIFECYCLE','A-POSTGIS-PRIMARY-KEY-DISCOVERY',*read(R/'resources/verification/reference3-cog-current-20261101/checkpoint.json')['qualifiedCommonUnits']]:assert report['implementationUnits'][name]['status']=='dev_verified_bound',name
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
public=[n for n in names if n.startswith(E.relative_to(R).as_posix()+'/')];assert not any('/private/' in n or '/reference/' in n or '/native-write-current/' in n or '/native-write-final/' in n for n in public)
summary=read(E/'summary.json')
for product in ['native','reference']:
 x=read(E/(product+'-current.json'));assert x['count']==198 and x['pass'] and not x['failures']
assert read(E/'fid-roundtrip-current.json')['pass'] and read(E/'fid-roundtrip-current.json')['databaseFidChecks']==18
assert read(E/'ownership-results.json')['count']==33 and read(E/'ownership-results.json')['pass']
assert read(E/'recovery-final-results.json')['count']==17 and read(E/'recovery-final-results.json')['pass']
result={'result':'PASS','baselineCommit':summary['baselineCommit'],'receiptHashesChecked':len(all_hashes),'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'sourceSnapshotFiles':len(snapshot['files']),'samples':sum(n.startswith('packaging/sample-data/') for n in snapshot['files']),'routedCasesEach':198,'selectedEqual':summary['selectedEqual'],'selectedDifferent':summary['selectedDifferent'],'fidAndHttpChecksEach':18,'ownershipCases':33,'recoverySafetyCases':17,'minimumRoleSchemas':6,'allCurrentlyBoundUnits':sum(v['status']=='dev_verified_bound' for v in report['implementationUnits'].values()),'nextExecutable':next_unit,'allOwnedProcessesStopped':True,'existingDataPreserved':True,'productSourceChanged':False,'wholeProductComplete':False,'packageInstallDeployment':False,'statusDocumentHashes':{n:sha(R/n) for n in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']}}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');print(json.dumps(result))
