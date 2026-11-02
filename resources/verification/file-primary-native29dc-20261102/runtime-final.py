from pathlib import Path
import hashlib,json,os,shutil,subprocess,sys,time
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,d):p.write_text(json.dumps(d,indent=2)+'\n',encoding='utf-8',newline='\n')
deadline=time.monotonic()+5400
while not (E/'build-gate.json').exists():
 assert time.monotonic()<deadline,'current source build deadline'
 time.sleep(2)
g=read(E/'build-gate.json');assert g['exit']==0 and not g['changedDuringGate']
for n,h in g['inputs'].items():assert sha(R/n)==h,n
source=R/g['artifact']['path'];assert sha(source)==g['artifact']['sha256']
target=R/'artifacts/build/file-primary-auto-schema-20261102/tastegeo-server.exe'
if target.exists():assert sha(target)==sha(source)
else:target.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(source,target)
save(E/'artifact.json',{'path':target.relative_to(R).as_posix(),'sha256':sha(target),'source':g['inputs'],'scope':'Development candidate only; previous Native29dc and fixtures retained. No package/install/deployment.'})
if not (E/'before-input-audit.json').exists():shutil.copy2(E/'input-audit.json',E/'before-input-audit.json')
d=read(E/'input-audit.json');d.update(nativeSha256=sha(target),rebuild=True,nativeCompiledInputsUnchanged=True,scope='Current build gate hashes verified; frozen reference bytes unchanged.');save(E/'input-audit.json',d)
profiles=[
 ('explicit','reference-live-final.py','native-live-final.py','verify-primary-keys-final.py','reference-final','private/native-fixed-final','reference-final-live.json','native-final-live.json'),
 ('absent','reference-absent-live-final.py','native-absent-live-final.py','verify-absent-final.py','reference-absent-final','private/native-absent-final','reference-absent-final-live.json','native-absent-final-live.json'),
 ('declarations','reference-declarations-final.py','native-declarations-final.py','verify-declarations-final.py','reference-declarations-final','private/native-declarations-final','reference-declarations-final-live.json','native-declarations-final-live.json')]
records=[]
def ready(marker,process):
 end=time.monotonic()+180
 while not (E/marker).exists():
  assert process.poll() is None,'Owned helper exited before ready'
  assert time.monotonic()<end,'Owned helper readiness deadline'
  time.sleep(.2)
for label,ref_script,native_script,verify,ref_state,native_state,ref_live,native_live in profiles:
 processes=[];logs=[];start=time.monotonic()
 try:
  for script,args,marker in [(ref_script,[],ref_live),(native_script,['fixed'],native_live)]:
   log=(E/('final-'+label+'-'+script+'.log')).open('wb');logs.append(log)
   p=subprocess.Popen([sys.executable,'-B',str(E/script),*args],stdout=log,stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW);processes.append(p);ready(marker,p)
  with (E/('final-'+label+'-verify.log')).open('wb') as log:
   p=subprocess.run([sys.executable,'-B',str(E/verify)],stdout=log,stderr=subprocess.STDOUT)
  records.append({'profile':label,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':sha(E/('final-'+label+'-verify.log')),'nativeSha256':sha(target)})
  save(E/'final-runtime-progress.json',records);assert p.returncode==0,label
 finally:
  for state in [ref_state,native_state]:
   if (E/state).is_dir():(E/state/'stop').touch()
  for p in reversed(processes):p.wait(timeout=60)
  for log in logs:log.close()
 print('Current PK profile PASS '+label,flush=True)
save(E/'final-runtime-final.json',{'pass':True,'gates':records,'nativeSha256':sha(target),'allHelpersExited':True})
