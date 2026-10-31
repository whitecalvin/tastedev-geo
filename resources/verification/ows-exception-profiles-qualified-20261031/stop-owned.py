from pathlib import Path
import json,subprocess,time,os
R=Path.cwd();E=R/'resources/verification/ows-exception-profiles-20261031';(E/'native-root/stop-resume').touch();(E/'reference/stop-resume2').touch()
for n in ['native-root-resume-shutdown.json','reference-resume2-shutdown.json']:
 for _ in range(120):
  if (E/n).exists():break
  time.sleep(.25)
 else:raise RuntimeError('Owned process did not stop: '+n)
pg=json.loads((E/'database.json').read_text());vendor=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';data=E/'pgdata';actual=subprocess.check_output([str(vendor/'psql.exe'),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','wfs_owner','-d','postgres','-c','SHOW data_directory'],text=True).strip();assert os.path.normcase(str(Path(actual).resolve()))==os.path.normcase(str(data.resolve())), 'Database target differs from owned fixture'
with (E/'pg-stop.log').open('wb') as f:p=subprocess.run([str(vendor/'pg_ctl.exe'),'-D',str(data),'-m','fast','-w','stop'],stdout=f,stderr=subprocess.STDOUT)
assert p.returncode==0;(E/'shutdown.json').write_text(json.dumps({'ownedNativeExited':json.loads((E/'native-root-resume-shutdown.json').read_text())['ownedNativeExited'],'ownedReferenceExited':json.loads((E/'reference-resume2-shutdown.json').read_text())['ownedReferenceExited'],'ownedPostgisStopped':True,'dataDirectoryVerifiedBeforeStop':True,'sourceDataKeysReceiptsRetained':True,'operationalServicesTouched':False,'adminOwnProcesses':'Separate admin-root-shutdown.json records its own cleanup'},indent=2)+'\n');print('Owned Native/Reference/PostGIS stopped; exact fixture directory verified and retained')
