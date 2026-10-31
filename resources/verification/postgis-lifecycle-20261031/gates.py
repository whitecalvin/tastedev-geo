from pathlib import Path
import hashlib,json,os,shutil,subprocess,sys
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());P=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};env.update(CARGO_TARGET_DIR=str(R/'target/release-gate'),CARGO_BUILD_JOBS='2',POSTGIS_URL=d['adminUrl'],TASTEGEO_LIFECYCLE_URL=d['url'],TASTEGEO_LIFECYCLE_ADMIN_URL=d['adminUrl'],TASTEGEO_LIFECYCLE_MARKER=d['marker'],TASTEGEO_LIFECYCLE_PORT=str(d['port']),TASTEGEO_TEST_DATA_DIR=d['data'])
resume=next((x.split('=',1)[1] for x in sys.argv if x.startswith('--resume=')),None)
def run(name,args,extra=None):
    global resume
    if resume:
        if name!=resume:return
        resume=None
    old=E/(name+'.log')
    if old.exists():old.rename(E/(name+'-attempt-'+str(len(list(E.glob(name+'-attempt-*.log')))+1)+'.log'))
    with (E/(name+'.log')).open('wb') as f:subprocess.run(args,env=env| (extra or {}),stdout=f,stderr=subprocess.STDOUT,check=True)
    print(name,'PASS',flush=True)
for mode in ['debug','release']:
    flags=[] if mode=='debug' else ['--release']
    run('postgis-'+mode,['cargo','test','-p','tastegeo-store-postgis',*flags])
    run('postgis-db-'+mode,['cargo','test','-p','tastegeo-store-postgis',*flags,'--lib','--','--ignored','--test-threads=1'])
    run('edit-'+mode,['cargo','test','-p','tastegeo-store-postgis',*flags,'--test','isolated_edit','--','--ignored','--test-threads=1'],{'POSTGIS_URL':d['editUrl'],'TASTEGEO_TEST_RUN':'life'+mode})
    run('lifecycle-'+mode+'-final',['cargo','test','-p','tastegeo-store-postgis',*flags,'--test','isolated_lifecycle','--','--ignored','--test-threads=1'])
    if mode=='release':run('transport-release',['cargo','test','-p','tastegeo-postgis-transport','--release'])
run('clippy',['cargo','clippy','-p','tastegeo-postgis-transport','-p','tastegeo-store-postgis','--all-targets','--all-features','--','-D','warnings'])
run('format',['cargo','fmt','-p','tastegeo-postgis-transport','-p','tastegeo-store-postgis','--','--check'])
run('server-release-build',['cargo','build','-p','tastegeo-server','--release'])
dst=R/'artifacts/build/postgis-lifecycle-20261031/tastegeo-server.exe';dst.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(R/'target/release-gate/release/tastegeo-server.exe',dst)
(E/'artifact.json').write_text(json.dumps({'path':dst.relative_to(R).as_posix(),'sha256':hashlib.sha256(dst.read_bytes()).hexdigest()},indent=2)+'\n')
