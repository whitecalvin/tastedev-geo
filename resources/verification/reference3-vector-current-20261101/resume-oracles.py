"""Resume only two groups whose copied immutable response ZIP was absent."""
from pathlib import Path
import hashlib,json,shutil,subprocess,sys,time
R=Path.cwd();E=Path(__file__).resolve().parent;O=R/'resources/verification/reference3-cog-current-20261101'
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,x):p.write_text(json.dumps(x,indent=2)+'\n',encoding='utf-8',newline='\n')
copied={}
old=read(O/'a-reference3-revalidation-receipt.json')
for p in O.glob('reused-*.zip'):
 assert old['outputs'][p.relative_to(R).as_posix()]==sha(p),p.name
 assert not (E/p.name).exists();shutil.copy2(p,E/p.name);copied[p.name]=sha(p)
save(E/'oracle-zip-resume.json',{'cause':'Bootstrap selected oracle JSON files but omitted matching immutable response ZIPs. No product defect; both owned failed Native processes exited in finally.', 'files':copied,'scope':'No passed runtime group, application test or compilation is repeated.'})
exe=str(R/read(E/'artifact-reuse.json')['path']);records=[]
for group,script,shutdown in [('common','regression-capture-final.py','common-current-shutdown.json'),('configured','regression-native-configured-r4.py','native-configured-r4-shutdown.json')]:
 assert read(E/shutdown)['ownedNativeExited']
 source=E/(group+'-current');target=E/'failed-fixtures'/(group+'-current')
 assert source.resolve().is_relative_to(E.resolve()) and target.resolve().is_relative_to(E.resolve())
 target.parent.mkdir(exist_ok=True);assert not target.exists();shutil.move(source,target)
 (E/(group+'.log')).rename(E/(group+'-attempt1-missing-oracle.log'))
 start=time.monotonic()
 with (E/(group+'.log')).open('wb') as f:p=subprocess.run([sys.executable,'-B',str(E/script),group+'-current',exe],stdout=f,stderr=subprocess.STDOUT)
 records.append({'name':group,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':sha(E/(group+'.log'))})
 save(E/'oracle-resume-gates.json',records);print(group,p.returncode,flush=True)
 assert p.returncode==0
