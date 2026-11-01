from pathlib import Path
import subprocess,os,json,hashlib,shutil
R=Path.cwd();E=Path(__file__).resolve().parent;env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG'))};env.update(CARGO_TARGET_DIR=str(R/'target/release-gate'),CARGO_BUILD_JOBS='2');done=[]
gates=[('debug-http-range',['cargo','test','-p','tastegeo-store-geotiff','--lib','http_range::tests::reads_strict_bounded_ranges_and_rejects_unsafe_urls','--','--exact']),('debug-real-cog',['cargo','test','-p','tastegeo-store-geotiff','--lib','tests::decodes_real_geotiff_through_bounded_http_ranges','--','--exact']),('debug-integration',['cargo','test','-p','tastegeo-store-geotiff','--test','read_grid']),('debug-doc',['cargo','test','-p','tastegeo-store-geotiff','--doc']),('clippy',['cargo','clippy','-p','tastegeo-store-geotiff','--all-targets','--all-features','--','-D','warnings']),('release-tests',['cargo','test','-p','tastegeo-store-geotiff','--release']),('server-release-build',['cargo','build','-p','tastegeo-server','--release'])]
for name,args in gates:
 with (E/(name+'.log')).open('wb') as f:p=subprocess.run(args,env=env,stdout=f,stderr=subprocess.STDOUT)
 assert p.returncode==0,name+' failed; preserve successful gates and inspect log'
 inputs={str(p.relative_to(R)):hashlib.sha256(p.read_bytes()).hexdigest() for p in (R/'crates/tastegeo-store-geotiff').rglob('*') if p.is_file()}
 (E/(name+'-passed.json')).write_text(json.dumps({'exit':0,'command':args,'inputs':inputs,'logSha256':hashlib.sha256((E/(name+'.log')).read_bytes()).hexdigest()},indent=2)+'\n');done.append(name);print(name,'PASS',flush=True)
dest=R/'artifacts/build/store003-20261101/tastegeo-server.exe';dest.parent.mkdir(parents=True,exist_ok=False);shutil.copy2(R/'target/release-gate/release/tastegeo-server.exe',dest)
(E/'artifact.json').write_text(json.dumps({'path':str(dest.relative_to(R)),'sha256':hashlib.sha256(dest.read_bytes()).hexdigest(),'version':'0.2.32','package':False},indent=2)+'\n')
