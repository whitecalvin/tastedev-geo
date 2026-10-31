from pathlib import Path
import hashlib,json,os,shutil,subprocess,sys
ROOT=Path.cwd(); R=Path(__file__).resolve().parent; APP=ROOT/'apps/admin'
NODE=ROOT/'resources/verification/node-security-20261029/node.exe'
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG'))}
env.update(TASTEGEO_DIST_DIR='.runtime/wfs-global-levels-20261031',NEXT_TELEMETRY_DISABLED='1')
before={n:(APP/n).read_bytes() for n in ['tsconfig.json','next-env.d.ts']}
for n,b in before.items():(R/(n+'.before')).write_bytes(b)
gates=json.loads((R/'admin-gates.json').read_text())['gates'] if '--build-only' in sys.argv else []
def run(name,args):
    with (R/(name+'.log')).open('wb') as log:
        result=subprocess.run([str(NODE),*args],cwd=APP,env=env,stdout=log,stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
    gates.append({'name':name,'command':[str(NODE),*args],'cwd':'apps/admin','exit':result.returncode})
    (R/'admin-gates.json').write_text(json.dumps({'gates':gates},indent=2)+'\n')
    if result.returncode:raise RuntimeError(name+' failed; resume from this gate')
try:
    if '--build-only' in sys.argv:
        pass
    elif '--resume' in sys.argv:
        run('admin-resume-connection',['--import','tsx','--test','--test-name-pattern','explicit anonymous, valid Basic and Bearer requests preserve their intended authentication','tests/connection-credentials.test.ts'])
    else:
        run('admin-tests',['--import','tsx','--test',*[str(p.relative_to(APP)) for p in (APP/'tests').glob('*.test.ts')]])
    if '--build-only' not in sys.argv:
        run('admin-server-tests',['--conditions=react-server','--import','tsx','--test',*[str(p.relative_to(APP)) for p in (APP/'tests/server').glob('*.test.ts')]])
        run('admin-lint',['node_modules/eslint/bin/eslint.js','.',*sum([['--ignore-pattern',p] for p in ['.runtime','.next','.next-verify','.next-e2e','test-results','playwright-report']],[])])
    name = 'admin-build-links-final' if '--links-final' in sys.argv else 'admin-build-defaults' if '--defaults' in sys.argv else 'admin-build-final-resume' if '--unrestricted-resume' in sys.argv else 'admin-build-final' if '--build-only' in sys.argv else 'admin-build'
    run(name,['node_modules/next/dist/bin/next','build'])
    dist=APP/env['TASTEGEO_DIST_DIR']; standalone=dist/'standalone'
    shutil.copytree(dist/'static',standalone/env['TASTEGEO_DIST_DIR']/'static',dirs_exist_ok=True)
    shutil.copytree(APP/'public',standalone/'public',dirs_exist_ok=True)
    shutil.copyfile(standalone/'server.js',standalone/'server.cjs')
    (R/'admin-build.json').write_text(json.dumps({'buildId':(dist/'BUILD_ID').read_text().strip(),'standalone':str(standalone.relative_to(ROOT)),'package':False},indent=2)+'\n')
finally:
    for n,b in before.items():
        (R/(n+'.build')).write_bytes((APP/n).read_bytes())
        (APP/n).write_bytes(b)
    (R/'admin-input-restoration.json').write_text(json.dumps({n:hashlib.sha256(b).hexdigest() for n,b in before.items()},indent=2)+'\n')
