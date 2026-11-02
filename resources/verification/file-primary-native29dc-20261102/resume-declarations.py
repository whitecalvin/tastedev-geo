from pathlib import Path
import hashlib,json,subprocess,sys,time
E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
def save(p,d):p.write_text(json.dumps(d,indent=2)+'\n',encoding='utf-8')
for original in ['reference-declarations-final.py','native-declarations-final.py','verify-declarations-final.py']:
 text=(E/original).read_text(encoding='utf-8').replace('declarations-final','declarations-resume')
 if original.startswith('verify'):
  text=text.replace("'/rest/workspaces/ne/datastores/NaturalEarth/featuretypes','POST'","'/rest/workspaces/ne/datastores/NaturalEarth/featuretypes.json','POST'")
  text=text.replace("declaration-final-bodies","declaration-resume-bodies")
 (E/original.replace('declarations-final','declarations-resume')).write_text(text,encoding='utf-8')
records=read(E/'final-runtime-progress.json');save(E/'first-final-runtime-attempt.json',records)
assert [x['exit'] for x in records]==[0,0,1]
records=records[:2];processes=[];logs=[];start=time.monotonic()
try:
 for script,args,marker in [('reference-declarations-resume.py',[],'reference-declarations-resume-live.json'),('native-declarations-resume.py',['fixed'],'native-declarations-resume-live.json')]:
  log=(E/(script+'.log')).open('wb');logs.append(log)
  p=subprocess.Popen([sys.executable,'-B',str(E/script),*args],stdout=log,stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW);processes.append(p)
  end=time.monotonic()+180
  while not (E/marker).exists():
   assert p.poll() is None,'helper exited'
   assert time.monotonic()<end,'readiness timeout'
   time.sleep(.2)
 with (E/'final-declarations-resume-verify.log').open('wb') as log:
  p=subprocess.run([sys.executable,'-B',str(E/'verify-declarations-resume.py')],stdout=log,stderr=subprocess.STDOUT)
 record={'profile':'declarations','exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':hashlib.sha256((E/'final-declarations-resume-verify.log').read_bytes()).hexdigest(),'nativeSha256':read(E/'artifact.json')['sha256'],'resumeReason':'Fixture POST corrected to supported .json endpoint; successful profiles reused unchanged.'}
 records.append(record);save(E/'final-runtime-progress.json',records)
 assert p.returncode==0,'declarations resume'
finally:
 for state in ['reference-declarations-resume','private/native-declarations-resume']:
  if (E/state).is_dir():(E/state/'stop').touch()
 for p in reversed(processes):p.wait(timeout=60)
 for log in logs:log.close()
save(E/'final-runtime-final.json',{'pass':True,'gates':records,'nativeSha256':read(E/'artifact.json')['sha256'],'allHelpersExited':True})
print('Final declarations PASS; prior two profiles reused.',flush=True)
