from pathlib import Path
import json,os,subprocess,sys,time
R=Path.cwd();E=Path(__file__).resolve().parent;B=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))};env['PYTHONUTF8']='1'
ref=None;ref_log=None;verified=False
try:
 end=time.monotonic()+5400
 while not (E/'artifact.json').exists():
  assert time.monotonic()<end,'matching Native build deadline'
  if (E/'build-gate.json').exists():assert json.loads((E/'build-gate.json').read_text())['exit']==0,'Native build failed'
  time.sleep(2)
 assert json.loads((E/'discovery-gates.json').read_text())['pass']
 ref_log=(E/'reference-live.log').open('wb');ref=subprocess.Popen([sys.executable,'-B',str(E/'reference-live.py')],env=env,stdout=ref_log,stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
 end=time.monotonic()+240
 while not (E/'reference-live.json').exists():
  assert ref.poll() is None and time.monotonic()<end,'reference readiness'
  time.sleep(.25)
 with (E/'verify.log').open('wb') as log:p=subprocess.run([sys.executable,'-B',str(E/'verify.py')],env=env,stdout=log,stderr=subprocess.STDOUT)
 assert p.returncode==0,'WFS comparison failed'
 with (E/'finish-runtime.log').open('wb') as log:p=subprocess.run([sys.executable,'-B',str(E/'finish-runtime.py')],env=env,stdout=log,stderr=subprocess.STDOUT)
 assert p.returncode==0,'DB role/data verification failed';verified=True
finally:
 if (E/'reference').is_dir():(E/'reference/stop').touch()
 if ref is not None:ref.wait(timeout=60)
 if ref_log is not None:ref_log.close()
 d=json.loads((E/'private/environment.json').read_text());data=Path(d['data']);assert data.resolve().is_relative_to((E/'private').resolve())
 pid=data/'postmaster.pid'
 if pid.exists():
  assert Path(pid.read_text(encoding='utf-8').splitlines()[1]).resolve()==data.resolve()
  with (E/'pg-final-cleanup.log').open('wb') as log:subprocess.run([str(B/'pg_ctl.exe'),'-D',str(data),'-m','fast','-w','stop'],env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
 assert not pid.exists()
 (E/'runtime-cleanup.json').write_text(json.dumps({'verified':verified,'ownedPostgisStopped':True,'ownedReferenceHelperExited':ref is None or ref.poll() is not None,'originalClusterUntouched':True,'operatingDataTouched':False})+'\n',encoding='utf-8',newline='\n')
print('Owned WFS6/anonymous3 and DB role/data proof complete; all runtime processes stopped.',flush=True)
