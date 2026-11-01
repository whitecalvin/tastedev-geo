"""Final current-source, proof and preservation audit; no app/tests are started."""
from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
r=read(E/'a-cog-source-identity-receipt.json');hashes=r['inputs']|r['outputs']
for n,h in hashes.items():assert sha(R/n)==h,n
assert sha(R/r['reference']['binding'])==r['reference']['bindingSha256']
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,(group,n)
a=read(E/'artifact.json');assert sha(R/a['path'])==a['sha256']
summary=read(E/'summary.json');assert summary['nativeSha256']==a['sha256'] and not summary['nativeRuntimeCommonRevalidated']
assert sha(R/summary['oldNativeArtifactPreserved']['path'])==summary['oldNativeArtifactPreserved']['sha256']
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert z.testzip() is None
 for n,h in raw['entries'].items():assert hashlib.sha256(z.read(n)).hexdigest()==h,n
 assert all('/' not in n and not n.endswith(('.pem','.key','.exe')) for n in z.namelist())
for n,x in raw['normalization'].items():assert sha(E/n)==x['reviewSha256'],n
for g in read(E/'gates-final.json'):
 assert g['exit']==0 and raw['entries'][g['name']+'.log']==g['logSha256'],g['name']
for mode in ['debug','release']:
 text=(E/(mode+'.log')).read_text(encoding='utf-8');assert sum(map(int,re.findall(r'test result: ok\. (\d+) passed',text)))==28
 for name in ['changed_source_cannot_publish_cached_schema_or_mix_pixels_after_reopen','active_raster_and_metadata_cancellation_leave_store_reusable','production_policy_still_rejects_private_https_before_http','cancelled_cached_read_exact_is_not_retried_as_an_interrupt']:assert name+' ... ok' in text,name
notes=read(E/'release-notes-contract.json');assert notes['count']==25 and notes['priorEntriesPreserved'] and sha(R/'docs/releases/next.md')==notes['currentSha256']
report=read(R/'docs/compatibility/product-roadmap.json');assert report['implementationUnits']['A-COG-SOURCE-IDENTITY']['status']=='dev_verified_bound'
for n,h in report['inputs'].items():assert sha(R/n)==h,n
snapshot=read(R/report['candidate']['sourceSnapshot']);assert sha(R/report['candidate']['sourceSnapshot'])==report['candidate']['sourceSnapshotSha256']
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
idx=read(E/'documentation-index.json')
for n,h in idx['documents'].items():assert sha(R/n)==h,n
assert sha(E/'RESULT.ko.md')==idx['resultSha256']
next_unit=next(t['id'] for t in report['backlog'] if t['executable']);assert next_unit==idx['next']==read(E/'checkpoint.json')['next']
assert report['implementationUnits']['A-REFERENCE3-REVALIDATION']['status']!='dev_verified_bound'
paths=subprocess.check_output(['git','ls-files','--modified','--others','--exclude-standard'],text=True).splitlines();bad=[]
for n in paths:
 p=R/n
 if not p.is_file() or p.suffix=='.zip':continue
 try:text=p.read_text(encoding='utf-8')
 except UnicodeDecodeError:continue
 bad.extend((n,i) for i,line in enumerate(text.splitlines(),1) if line.endswith((' ','\t')) or re.match(r'^ +\t',line))
assert not bad,bad[:12]
public=[n for n in paths if n.startswith(E.relative_to(R).as_posix()+'/')];assert not any('/target/' in n or '/private/' in n for n in public)
result={'result':'PASS','baselineCommit':summary['baselineCommit'],'nativeSha256':a['sha256'],'receiptHashesChecked':len(hashes),'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'sourceSnapshotFiles':len(snapshot['files']),'samples':sum(n.startswith('packaging/sample-data/') for n in snapshot['files']),'rawArchiveEntries':len(raw['entries']),'debugPassed':28,'releasePassed':28,'clippyFormatAndNativeBuildPassed':True,'releaseLanguages':25,'productionOutboundPolicyPreserved':True,'oldNativePreserved':True,'operatingDataTouched':False,'cogAdapterQualified':True,'newNativeCommonQualified':False,'allCurrentlyBoundUnits':sum(x['status']=='dev_verified_bound' for x in report['implementationUnits'].values()),'nextExecutable':next_unit,'wholeProductComplete':False,'packageInstallDeployment':False,'statusDocumentHashes':idx['documents']}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');print(json.dumps(result))
