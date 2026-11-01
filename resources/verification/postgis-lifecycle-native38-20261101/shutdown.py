from pathlib import Path
import json,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());P=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';base=[str(P/'psql.exe'),'-X','-At','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_lifecycle_20261031','-c']
assert subprocess.check_output(base+['SELECT marker FROM public.test_environment'],text=True).strip()==d['marker']
assert Path(subprocess.check_output(base+["SELECT current_setting('data_directory')"],text=True).strip()).resolve()==Path(d['data']).resolve()
for name in ['reference','reference-tls']:(E/name/'stop').touch()
with (E/'owned-pg-shutdown.log').open('wb') as f:subprocess.run([str(P/'pg_ctl.exe'),'-D',d['data'],'-m','fast','-w','stop'],stdout=f,stderr=subprocess.STDOUT,check=True)
(E/'owned-shutdown.json').write_text(json.dumps({'ownedPostgisStopped':True,'identityAndMarkerChecked':True,'referenceSupervisorStopRequested':True,'operatingDataTouched':False,'fixturesRetained':True},indent=2)+'\n');print('Owned DB stopped; both owned reference supervisors requested to stop.')
