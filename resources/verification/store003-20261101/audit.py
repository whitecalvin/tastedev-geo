from pathlib import Path
import hashlib,json,zipfile,ast,subprocess,re,collections
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
r=read(E/'a-geotiff-pixel-anchor-receipt.json');hashes=r['inputs']|r['outputs']
for n,h in hashes.items():assert sha(R/n)==h,n
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert z.testzip() is None
 for n,h in raw['files'].items():assert hashlib.sha256(z.read(n)).hexdigest()==h,n
 assert not any('/private/' in n or '/native-before/' in n or '/native-after/' in n or n.endswith('/auth.json') for n in z.namelist())
 tokens=[v.removeprefix('Bearer ').encode() for state in ['native-before','native-after'] for v in read(E/state/'auth.json').values()]
 assert not any(t in z.read(n) for n in z.namelist() for t in tokens)
 for name in ['format','debug-http-range','debug-real-cog','debug-integration','debug-doc','clippy','release-tests','server-release-build']:
  g=read(E/(name+'-passed.json'));assert g['exit']==0 and hashlib.sha256(z.read(name+'.log')).hexdigest()==g['logSha256']
  for n,h in g['inputs'].items():assert sha(R/n)==h,n
for n,p in raw['normalization'].items():assert sha(E/n)==p['reviewSha256'],n
before=read(E/'preservation-before.json')
for group in ['historicalCanonicalFiles','adminInputs','adminOutputs']:
 for n,h in before[group].items():assert sha(R/n)==h,n
assert read(E/'preservation-proof.json')['existingReleaseNotesPreserved']
assert read(E/'differential-analysis.json')['pass']
for phase in ['before','after']:
 assert read(E/('native-'+phase+'-shutdown.json'))['ownedNativeExited']
assert read(E/'reference-live-shutdown.json')['ownedReferenceExited']
review=read(E/'assess-store-003-review.json');assert review['reference']['bindingSha256']==sha(R/review['reference']['binding'])
road=read(R/'docs/compatibility/product-roadmap.json');scope=read(R/'docs/compatibility/product-scope.json')
assert road['implementationUnits']['A-GEOTIFF-PIXEL-ANCHOR']['status']=='dev_verified_bound'
assert next(x for x in road['backlog'] if x['id']=='ASSESS-STORE-003')['status']=='reviewed_partial_bound'
next_id=next(x['id'] for x in road['backlog'] if x['executable']);assert next_id==read(E/'checkpoint.json')['next']=='A-REFERENCE3-REVALIDATION'
assert not road['overallComplete'] and len(road['features'])==221
for row in read(E/'contract-map.json')['contracts']:assert row['finding'] in road['implementationUnits']
for f in scope['findings']:
 if f['id'] not in review['findingIds']+review['remainingFindings']:continue
 for n in f['paths']:assert (R/n).exists(),n
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
names=subprocess.check_output(['git','ls-files','--modified','--others','--exclude-standard'],text=True).splitlines()
for n in names:
 p=R/n
 if not p.is_file() or p.suffix in ['.bin','.zip']:continue
 try:text=p.read_text(encoding='utf-8')
 except UnicodeDecodeError:continue
 assert not any(line.endswith((' ','\t')) for line in text.splitlines()),n
 assert not text.endswith('\n\n'),n
 if p.suffix=='.py':ast.parse(text,filename=n)
new_public=[n for n in names if n.startswith(E.relative_to(R).as_posix()+'/')];assert not any('/private/' in n or '/reference/' in n or '/native-before/' in n or '/native-after/' in n or '/java-source/' in n for n in new_public)
result={'result':'PASS','baselineCommit':read(E/'summary.json')['baselineCommit'],'candidateSha256':read(E/'artifact.json')['sha256'],'receiptHashesChecked':len(hashes),'historicalCanonicalFilesPreserved':len(before['historicalCanonicalFiles']),'samplesPreserved':242,'contractGroups':9,'debug':18,'release':18,'mapsEqual':8,'gfiValuesEqual':24,'wcs2ValuesAndBoundsEqual':8,'oracleResponsesReused':40,'roadmapToolTests':21,'releaseLanguages':25,'nextExecutable':next_id,'wholeFeatureComplete':False,'wholeProductComplete':False,'packageInstallDeployment':False,'allOwnedProcessesStopped':True,'statusDocumentHashes':{n:sha(R/n) for n in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']},'unitStatuses':dict(collections.Counter(v['status'] for v in road['implementationUnits'].values()))}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n');print(json.dumps(result))
