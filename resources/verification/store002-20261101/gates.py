from pathlib import Path
import hashlib,json,os,re,shutil,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))};env.update(CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='1')
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','Cargo.toml','Cargo.lock','rust-toolchain.toml'],text=True).splitlines();source={n:sha(R/n) for n in names if (R/n).is_file()};(E/'gate-inputs.json').write_text(json.dumps(source,indent=2)+'\n')
pkgs=['-p','tastegeo-catalog','-p','tastegeo-rest-api','-p','tastegeo-store-geopackage','-p','tastegeo-server'];mechanical=['-p','tastegeo-external-services','-p','tastegeo-wms']
rows=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',(E/'debug.log').read_text(encoding='utf-8'));assert sum(int(a) for a,_,_ in rows)==468 and all(b=='0' for _,b,_ in rows)
g=[{'name':'debug','exit':0,'passed':468,'ignored':12,'logSha256':sha(E/'debug.log'),'sourceStableAtResume':True}]
for name,cmd in [('release-tests',['cargo','test','--release',*pkgs]),('clippy',['cargo','clippy',*pkgs,*mechanical,'--all-targets','--all-features','--','-D','warnings']),('format',['cargo','fmt',*pkgs,*mechanical,'--','--check']),('native-release-build',['cargo','build','--release','-p','tastegeo-server','--bin','tastegeo-server'])]:
 start=time.monotonic()
 with (E/(name+'.log')).open('wb') as f:p=subprocess.run(cmd,env=env,stdout=f,stderr=subprocess.STDOUT)
 g.append({'name':name,'command':cmd,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':sha(E/(name+'.log'))});(E/'gates-progress.json').write_text(json.dumps(g,indent=2)+'\n');print(name,p.returncode,flush=True)
 if p.returncode:raise SystemExit(p.returncode)
assert source=={n:sha(R/n) for n in source}
rows=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',(E/'release-tests.log').read_text(encoding='utf-8'));assert sum(int(a) for a,_,_ in rows)==468 and all(b=='0' for _,b,_ in rows)
exe=R/'target/release-gate/release/tastegeo-server.exe';dest=R/'artifacts/build/store002-20261101/tastegeo-server.exe';dest.parent.mkdir(parents=True,exist_ok=True)
assert not dest.exists();shutil.copy2(exe,dest);assert sha(dest)==sha(exe)
(E/'artifact.json').write_text(json.dumps({'path':dest.relative_to(R).as_posix(),'sha256':sha(dest),'source':source,'scope':'Development Native executable; no package/install/deployment'},indent=2)+'\n');(E/'gates-final.json').write_text(json.dumps(g,indent=2)+'\n');print('New Native artifact verified '+sha(dest),flush=True)
