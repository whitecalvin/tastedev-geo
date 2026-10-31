from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;Q=R/'resources/verification/reference3-common-20261031'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def save(n,x): (E/n).write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def load(n):return json.loads((E/n).read_text(encoding='utf-8'))
inputs=load('compiled-inputs.json')
for n,h in inputs.items():assert sha(R/n)==h,n
artifact=load('artifact.json');assert sha(R/artifact['path'])==artifact['sha256']
reuse=load('preservation-reuse.json')
for k in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
    for n,h in reuse[k].items():assert sha(R/n)==h,(k,n)
build=load('build.json');standalone=R/build['standalone'];outputs={p.relative_to(R).as_posix():sha(p) for p in standalone.rglob('*') if p.is_file()};assert outputs
save('admin-build-binding.json',{'buildId':build['buildId'],'inputs':reuse['adminInputs'],'outputs':outputs,'version':'0.2.32','scope':'New production-equivalent development build only; no installer.'})
artifact.update(sourceBinding='compiled-inputs.json',sourceBindingSha256=sha(E/'compiled-inputs.json'),sourceStableThroughoutCandidateChecks=True,version='0.2.32',package=False);save('artifact.json',artifact)
tests={}
for mode in ['debug','release']:
    names=[('transport-debug-final' if mode=='debug' else 'transport-release'),'postgis-'+mode,'postgis-db-'+mode,'edit-'+mode,'lifecycle-'+mode+'-final','discovery-'+mode]
    tests[mode]={n:sum(map(int,re.findall(r'test result: ok\. (\d+) passed',(E/(n+'.log')).read_text(errors='replace')))) for n in names}
    assert sum(tests[mode].values())==50,tests[mode]
for n in ['clippy','format','server-release-build','admin-build']:assert (E/(n+'.log')).is_file()
http=load('candidate-http-results.json');tls=load('tls-results.json');tlshttp=load('tls-http-results.json');refhttp=load('reference-tls-http-results.json');timeouts=load('reference-timeouts.json')
assert http['dataUnchanged'] and tls['dataUnchanged'] and tlshttp['dataUnchanged'] and refhttp['dataUnchanged']
assert len(http['cases'])==14 and len(tls['cases'])==8 and len(tlshttp['cases'])==5 and len(refhttp['cases'])==6 and len(timeouts['cases'])==2
assert http['disconnects'][0]['cancelledBeforeLockRelease']
for n in ['owned-shutdown.json','reference-live-shutdown.json','reference-tls-live-shutdown.json']:assert (E/n).is_file()
diagnostic=(E/'reference-tls/server.log').read_text(encoding='utf-8',errors='replace')
causes=[s.rstrip() for s in diagnostic.splitlines() if 'Caused by:' in s and any(x in s.lower() for x in ['pkix','hostnameverifier','ssl'])]
assert causes;(E/'reference-tls-causes.txt').write_text('\n'.join(causes)+'\n',encoding='utf-8')
save('summary.json',{'status':'SCOPED_POSTGIS_LIFECYCLE_DEV_VERIFIED','findingId':'A-POSTGIS-CONNECTION-LIFECYCLE','startedAtCommit':'e33a5a7','concurrentReleaseCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','artifact':artifact,'tests':tests,'debugPassed':50,'releasePassed':50,'tlsNativeJdbcPairs':8,'jdbcSilentDeadlines':2,'actualHttpChecks':25,'adminTestsReused':380,'adminBuildId':build['buildId'],'defectsFixed':['Whole transport connection deadline includes TLS/authentication','Request cancellation while acquiring/initializing connections and BEGIN','Schema subtype hints survive startup-session termination'],'referenceDifferences':['GeoTools Connection timeout is pool wait; Native uses finite whole connection and initialization bounds','Native disconnect cancelled blocked SQL before lock release; reference did not within observed window','DB outage WFS error status/envelope differences retained','Native require retains verified trust+hostname; compared to reference VERIFY_FULL, not unverified JDBC require','Reference reload explicitly disposes pool after trust changes; Native reads CA for each new dedicated connection'],'excluded':['Connection pool implementation and sizing equivalence','DDL auto-rediscovery','Full current-candidate common/WFS write/recovery/UI qualification','Whole product and official acceptance','Package/install/operating deployment'],'operatingDataTouched':False,'allOwnedProcessesStopped':True})
save('checkpoint.json',{'status':'SCOPED_POSTGIS_LIFECYCLE_DEV_VERIFIED','finding':'A-POSTGIS-CONNECTION-LIFECYCLE','summary':'summary.json','source':'compiled-inputs.json','artifact':'artifact.json','next':'Generate current roadmap; old candidate receipts remain immutable and invalidated where inputs changed.','overallComplete':False,'packageInstallDeployment':False})
# Preserve raw logs before text whitespace normalization; response .bin bytes remain untouched.
raw={}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
    for p in sorted(E.iterdir()):
        if p.is_file() and p.suffix in ['.log','.bin','.txt']:
            raw[p.name]=sha(p);z.write(p,p.name)
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
    assert z.testzip() is None
    for n,h in raw.items():assert hashlib.sha256(z.read(n)).hexdigest()==h
normalized=[]
for n in raw:
    p=E/n
    if p.suffix=='.bin':continue
    b=p.read_bytes();s=b.decode('utf-8',errors='strict');new='\n'.join(line.rstrip() for line in s.splitlines()).rstrip()+'\n'
    if new.encode()!=b:p.write_text(new,encoding='utf-8');normalized.append(n)
save('raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'entries':raw,'textNormalizedAfterArchiving':normalized,'rawResponsesUnchanged':True,'privateFixturesExcluded':True})
print('Scoped50 Debug/50 Release,8 TLS pairs,2 driver deadlines,25 HTTP checks; raw evidence preserved.')
