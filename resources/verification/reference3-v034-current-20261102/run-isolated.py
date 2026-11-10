from pathlib import Path
import json,os,subprocess,sys,time
E=Path(__file__).resolve().parent
env=dict(os.environ,PYTHONUTF8='1');logs=[];processes=[]
try:
 log=(E/'reference-live.log').open('wb');logs.append(log)
 ref=subprocess.Popen([sys.executable,'-B',str(E/'reference-live.py')],env=env,stdout=log,stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW);processes.append(ref)
 end=time.monotonic()+200
 while not (E/'reference-live.json').exists():
  assert ref.poll() is None,'reference exited'
  assert time.monotonic()<end,'reference readiness timeout'
  time.sleep(.25)
 for script in ['run-gates.py','legacy-run.py']:
  tmp=E/'private-tmp'/script;tmp.mkdir(parents=True,exist_ok=True)
  with (E/(script+'.log')).open('wb') as log:
   p=subprocess.run([sys.executable,'-B',str(E/script)],env=dict(env,TEMP=str(tmp),TMP=str(tmp),TMPDIR=str(tmp)),stdout=log,stderr=subprocess.STDOUT)
  print(script,p.returncode,flush=True);assert p.returncode==0,script
finally:
 if (E/'reference').is_dir():(E/'reference/stop').touch()
 for p in processes:p.wait(timeout=60)
 for log in logs:log.close()
