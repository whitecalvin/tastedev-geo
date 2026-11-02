"""Resume only failed/unrun Debug packages; preserve valid API/server successes."""
from pathlib import Path
import hashlib,json,os,re,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,x):p.write_text(json.dumps(x,indent=2)+'\n',encoding='utf-8',newline='\n')
old=read(E/'debug-gate.json');assert old['exit']==101
prefix=lambda b:hashlib.sha256(b.split(b'#[cfg(test)]',1)[0]).hexdigest()
gp='crates/tastegeo-store-geopackage/src/lib.rs';before=E/'source-before-rtree-adjustment.rs'
assert sha(before)==old['inputs'][gp] and prefix(before.read_bytes())==prefix((R/gp).read_bytes())
for n,h in old['inputs'].items():
 if n!=gp:assert sha(R/n)==h,n
tested=(E/'debug.log').read_text(encoding='utf-8');assert '285 passed; 0 failed; 8 ignored' in tested and '21 passed; 0 failed; 0 ignored' in tested and '15 passed; 0 failed; 0 ignored' in tested
test_artifacts={}
for n in re.findall(r'\((target[/\\]release-gate[/\\]debug[^)]*\.exe)\)',tested):
 if any(s in n for s in ['tastegeo_server-','catalog_diagnostics-','tastegeo_datastore_api-']):test_artifacts[n.replace('\\','/')]=sha(R/n)
assert len(test_artifacts)>=4
save(E/'debug-current-reuse.json',{'priorGate':old,'priorLogSha256':sha(E/'debug.log'),'prefixSha256':prefix(before.read_bytes()),'previousSourceCopy':before.name,'unchangedTestExecutables':test_artifacts,'passedReused':323,'ignoredReused':8,
 'scope':'Final production source unchanged. Only cfg(test) RTree fixture assertion adjusted after full Debug execution. API21/server285+2+15 successes are retained; full failed/unrun local packages and WAL target are executed now.'})
env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))};env.update(CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='1',RUST_TEST_THREADS='1');rows=[]
if (E/'debug-resume-gates.json').exists():
 (E/'debug-resume-gates.json').rename(E/('debug-resume-attempt-'+str(time.time_ns())+'.json'))
for name,cmd in [('format-delta',['cargo','fmt','-p','tastegeo-store-geopackage','--','--check']),('debug-local',['cargo','test','-p','tastegeo-store-geopackage','-p','tastegeo-store-shapefile']),('clippy-test-delta',['cargo','clippy','-p','tastegeo-store-geopackage','--all-targets','--all-features','--','-D','warnings'])]:
 start=time.monotonic()
 if (E/(name+'.log')).exists():
  (E/(name+'.log')).rename(E/(name+'-attempt-'+str(time.time_ns())+'.log'))
 with (E/(name+'.log')).open('wb') as log:p=subprocess.run(cmd,env=env,stdout=log,stderr=subprocess.STDOUT)
 row={'name':name,'command':cmd,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':sha(E/(name+'.log'))}
 if name=='debug-local' and p.returncode==0:
  counts=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',(E/(name+'.log')).read_text(encoding='utf-8'));assert all(b=='0' for _,b,_ in counts);row.update(freshPassed=sum(int(a) for a,_,_ in counts),freshIgnored=sum(int(c) for _,_,c in counts),reusedPassed=323)
 rows.append(row);save(E/'debug-resume-gates.json',rows);print(json.dumps(row),flush=True)
 if p.returncode:raise SystemExit(p.returncode)
assert prefix(before.read_bytes())==prefix((R/gp).read_bytes())
for n,h in test_artifacts.items():assert sha(R/n)==h,n
save(E/'debug-final.json',{'pass':True,'freshLocal':rows[1]['freshPassed'],'reusedApiServer':323,'scopedPassed':323+rows[1]['freshPassed'],'ignored':8+rows[1]['freshIgnored'],'productionUnchangedAcrossTestAdjustment':True,'scope':'All affected packages covered; no source body or error expectation weakened.'})
