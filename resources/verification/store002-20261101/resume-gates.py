from pathlib import Path
import hashlib,json,os,re,shutil,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))};env.update(CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='1')
names=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','resources/vendor','Cargo.toml','Cargo.lock','rust-toolchain.toml'],text=True).splitlines();source={n:sha(R/n) for n in names if (R/n).is_file()};(E/'final-gate-inputs.json').write_text(json.dumps(source,indent=2)+'\n')
reuse=json.loads((E/'rest-api-test-reuse.json').read_text());assert sha(R/'crates/tastegeo-rest-api/src/lib.rs')==reuse['currentSourceSha256']
assert json.loads((E/'gate-inputs.json').read_text())['crates/tastegeo-rest-api/src/lib.rs']==reuse['testedSourceSha256']
normalize=lambda x:'\n'.join(line for line in x.splitlines() if not line.lstrip().startswith('///'))
assert hashlib.sha256(normalize((R/'crates/tastegeo-rest-api/src/lib.rs').read_text(encoding='utf-8')).encode()).hexdigest()==reuse['nonRustdocTextSha256']
pkgs=['-p','tastegeo-catalog','-p','tastegeo-store-geopackage','-p','tastegeo-server'];g=[{'name':'clippy-applicable','exit':0,'logSha256':sha(E/'clippy-applicable-passed.log'),'scope':'Six affected packages; updated GeoPackage test then checked separately.'},{'name':'clippy-test-delta','exit':0,'logSha256':sha(E/'clippy-geopackage-test-delta.log'),'scope':'Only subsequent source delta is the GeoPackage bbox test.'}]
for name,cmd in [('debug',['cargo','test',*pkgs]),('release-tests',['cargo','test','--release',*pkgs]),('format',['cargo','fmt',*pkgs,'-p','tastegeo-rest-api','-p','tastegeo-external-services','-p','tastegeo-wms','--','--check']),('native-release-build',['cargo','build','--release','-p','tastegeo-server','--bin','tastegeo-server'])]:
 start=time.monotonic()
 with (E/(name+'.log')).open('wb') as f:p=subprocess.run(cmd,env=env,stdout=f,stderr=subprocess.STDOUT)
 row={'name':name,'command':cmd,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':sha(E/(name+'.log'))}
 if name in ['debug','release-tests'] and p.returncode==0:
  text=(E/(name+'.log')).read_text(encoding='utf-8');rows=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',text);count=sum(int(a) for a,_,_ in rows);assert count==439 and all(b=='0' for _,b,_ in rows);row.update(freshPassed=439,reusedRestApi=29,totalScoped=468,ignored=sum(int(c) for _,_,c in rows))
 g.append(row);(E/'gates-resume-progress.json').write_text(json.dumps(g,indent=2)+'\n');print(name,p.returncode,flush=True)
 if p.returncode:raise SystemExit(p.returncode)
assert source=={n:sha(R/n) for n in source}
exe=R/'target/release-gate/release/tastegeo-server.exe';dest=R/'artifacts/build/store002-20261101/tastegeo-server.exe';dest.parent.mkdir(parents=True,exist_ok=True);assert not dest.exists();shutil.copy2(exe,dest);assert sha(dest)==sha(exe)
(E/'artifact.json').write_text(json.dumps({'path':dest.relative_to(R).as_posix(),'sha256':sha(dest),'source':source,'scope':'Development executable; previous candidates/caches preserved. No package/install/deployment.'},indent=2)+'\n');(E/'gates-final.json').write_text(json.dumps(g,indent=2)+'\n');print('New Native artifact verified '+sha(dest),flush=True)
