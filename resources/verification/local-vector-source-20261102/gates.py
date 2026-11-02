from pathlib import Path
import hashlib,json,os,re,subprocess,sys,time
R=Path.cwd();E=Path(__file__).resolve().parent
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,x):p.write_text(json.dumps(x,indent=2)+'\n',encoding='utf-8',newline='\n')
env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))};env.update(CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='1')
pkgs=['-p', 'tastegeo-datastore-api','-p','tastegeo-store-shapefile','-p','tastegeo-store-geopackage','-p','tastegeo-server']
mode=sys.argv[1]
commands={'format':['cargo','fmt',*pkgs], 'debug':['cargo','test',*pkgs], 'clippy':['cargo','clippy',*pkgs,'--all-targets','--all-features','--','-D','warnings'], 'release':['cargo','test','--release',*pkgs], 'build':['cargo','build','--release','-p','tastegeo-server','--bin','tastegeo-server']}
commands['format-check']=['cargo','fmt',*pkgs,'--','--check']
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','resources/vendor','Cargo.toml','Cargo.lock','rust-toolchain.toml'],text=True).splitlines()
before={n:sha(R/n) for n in names if (R/n).is_file()}
start=time.monotonic();log=E/(mode+'.log')
if log.exists():log.rename(E/(mode+'-attempt-'+str(time.time_ns())+'.log'))
with log.open('wb') as output:p=subprocess.run(commands[mode],env=env,stdout=output,stderr=subprocess.STDOUT)
after={n:sha(R/n) for n in before}
record={'name':mode,'command':commands[mode],'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':sha(log),'inputs':after,'changedDuringGate':[n for n in before if before[n]!=after[n]],'environment':{'CARGO_TARGET_DIR':'target/release-gate','CARGO_BUILD_JOBS':'1','productionEnvRemoved':True}}
record['environment']['RUST_TEST_THREADS']=env.get('RUST_TEST_THREADS','default')
if mode in ['debug','release'] and p.returncode==0:
 rows=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',log.read_text(encoding='utf-8'));record.update(passed=sum(int(a) for a,_,_ in rows),ignored=sum(int(c) for _,_,c in rows));assert all(b=='0' for _,b,_ in rows)
if mode=='build' and p.returncode==0:
 artifact=R/'target/release-gate/release/tastegeo-server.exe'
 record['artifact']={'path':artifact.relative_to(R).as_posix(),'sha256':sha(artifact),'bytes':artifact.stat().st_size}
save(E/(mode+'-gate.json'),record);save(E/'checkpoint.json',{'status':'IN_PROGRESS','finding':'A-LOCAL-VECTOR-SOURCE-LIFECYCLE','lastGate':mode,'exit':p.returncode,'overallComplete':False,'next':'Only failed/invalidated gates; fixed-reference source replacement HTTP and status binding remain.'})
print(json.dumps({k:v for k,v in record.items() if k not in ['inputs']}),flush=True)
raise SystemExit(p.returncode)
