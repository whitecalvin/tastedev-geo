from pathlib import Path
import hashlib,json,os,re,shutil,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
g=json.loads((E/'schema-debug-gate.json').read_text(encoding='utf-8'))
assert g['exit']==101 and not g['changedDuringGate']
assert all(sha(R/n)==h for n,h in g['inputs'].items())
log=(E/'schema-debug.log').read_text(encoding='utf-8')
assert '284 passed; 1 failed; 8 ignored' in log and 'left: 408' in log
assert log.count(' ... FAILED')==1
assert 'geopackage_catalog_bootstrap_streams_filtered_wfs_without_source_writes ... ok' in log
shutil.copy2(E/'schema-debug-gate.json',E/'schema-debug-failed-gate.json')
env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))}
env.update(CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='1',RUST_TEST_THREADS='1')
commands=[['cargo','test','-p','tastegeo-server','--lib','tests::admin_samples_register_geoserver_samples_into_a_running_catalog','--','--exact'],['cargo','test','-p','tastegeo-server','--bin','tastegeo-server','--bin','catalog-diagnostics'],['cargo','test','-p','tastegeo-server','--doc']]
records=[]
for i,cmd in enumerate(commands):
 path=E/('schema-debug-resume-'+str(i)+'.log');start=time.monotonic()
 with path.open('wb') as output:ret=subprocess.run(cmd,env=env,stdout=output,stderr=subprocess.STDOUT)
 rec={'command':cmd,'exit':ret.returncode,'seconds':round(time.monotonic()-start,2),'log':path.name,'logSha256':sha(path)}
 rows=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',path.read_text(encoding='utf-8'))
 rec.update(passed=sum(int(a) for a,b,c in rows),ignored=sum(int(c) for a,b,c in rows));records.append(rec)
 (E/'schema-debug-resume.json').write_text(json.dumps(records,indent=2)+'\n')
 print(json.dumps(rec),flush=True)
 assert ret.returncode==0,'Only failing scope retried; inspect log before further gates'
assert sum(x['passed'] for x in records)==18
assert all(sha(R/n)==h for n,h in g['inputs'].items())
g.update(exit=0,passed=302,ignored=9,aggregate=True,log='schema-debug.log',failedAttemptPreserved='schema-debug-failed-gate.json',resume='schema-debug-resume.json',scope='284 successful current lib tests retained, failed 408 sample-import request retried alone without changing input or timeout; remaining 17 binary tests and doc tests run once.')
(E/'schema-debug-gate.json').write_text(json.dumps(g,indent=2)+'\n')
