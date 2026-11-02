from pathlib import Path
import hashlib,json,os,re,shutil,subprocess,sys,time
R=Path.cwd();E=Path(__file__).resolve().parent;sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
old=json.loads((E/'debug-gate.json').read_text());assert old['exit']==101 and not old['changedDuringGate']
for n,h in old['inputs'].items():assert sha(R/n)==h,n
text=(E/'debug.log').read_text(encoding='utf-8');assert '282 passed; 3 failed; 8 ignored' in text and 'code: 10013' in text
shutil.copy2(E/'debug-gate.json',E/'debug-attempt1-sandbox-gate.json');shutil.copy2(E/'debug.log',E/'debug-attempt1-sandbox.log')
exe=R/re.search(r'Running unittests src\\lib.rs \(([^)]+\.exe)\)',text).group(1)
env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))};env.update(CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='1',RUST_TEST_THREADS='1')
jobs=[('server-lib-socket-retry',[str(exe),'--exact','tests::disconnected_http_client_is_bounded_by_stream_deadline','tests::graceful_shutdown_completes_server_task','tests::jwt_bearer_tokens_sign_users_in','--test-threads=1']),('server-bins',['cargo','test','-p','tastegeo-server','--bins']),('server-doc',['cargo','test','-p','tastegeo-server','--doc']),('geopackage',['cargo','test','-p','tastegeo-store-geopackage'])]
records=[];passed=282;ignored=8
for name,command in jobs:
 start=time.monotonic();path=E/('debug-'+name+'.log')
 with path.open('wb') as log:p=subprocess.run(command,env=env,stdout=log,stderr=subprocess.STDOUT)
 record={'name':name,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':sha(path)};records.append(record)
 (E/'debug-resume-progress.json').write_text(json.dumps(records,indent=2)+'\n',encoding='utf-8',newline='\n');print(name,p.returncode,flush=True);assert p.returncode==0,name
 rows=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',path.read_text(encoding='utf-8'));assert rows
 passed+=sum(int(a) for a,_,_ in rows);ignored+=sum(int(c) for _,_,c in rows)
assert (passed,ignored)==(412,9),(passed,ignored)
after={n:sha(R/n) for n in old['inputs']};assert after==old['inputs']
proof={'reusedSuccessfulServerLibCases':282,'retriedPermissionFailures':3,'remainingTargets':'Server binaries/docs and GeoPackage tests had not run after first failure.','gates':records,'passed':passed,'ignored':ignored,'unchangedInputs':True,'reason':'Sandbox local socket denial10013; failed3 only rerun with loopback permission. No product source change.'}
(E/'debug.log').write_text(json.dumps(proof,indent=2)+'\n',encoding='utf-8',newline='\n')
old.update(exit=0,passed=passed,ignored=ignored,logSha256=sha(E/'debug.log'),resume=proof,command=['resume-native.py','individual failed tests and remaining targets'],inputs=after)
(E/'debug-gate.json').write_text(json.dumps(old,indent=2)+'\n',encoding='utf-8',newline='\n')
for mode in ['clippy','release']:
 p=subprocess.run([sys.executable,'-B',str(E/'native-gates.py'),mode],env=env);assert p.returncode==0,mode
