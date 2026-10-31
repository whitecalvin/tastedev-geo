from pathlib import Path
import json,subprocess,sys,shutil,hashlib
E=Path(__file__).resolve().parent;R=Path.cwd();auth=json.loads((E/'native-final/auth.json').read_text());base=json.loads((E/'native-final-live.json').read_text())['baseUrl']
for script,label in [('legacy-matrix.py','native-final-matrix'),('legacy-extra.py','native-final-extra'),('legacy-capabilities.py','native-final-capabilities'),('legacy-roundtrip.py','native-final-roundtrip')]:
 with (E/(label+'.log')).open('wb') as log:p=subprocess.run([sys.executable,'-B',str(E/script),base,label,auth['admin'],auth['reader']],stdout=log,stderr=subprocess.STDOUT)
 assert p.returncode==0,label+' failed; inspect log'
 d=json.loads((E/(label+'.json')).read_text());assert not d.get('functionalFailures'),label;print(label,d['count'],'PASS',flush=True)
old=R/'resources/verification/wfs-global-levels-20261031'
for script in ['workflow.py','restart-concurrency.py']:
 s=(old/script).read_text().replace('wfs-global-levels-20261031','wfs-legacy-write-20261031').replace('native-write-final','native-final')
 (E/script).write_text(s)
with (E/'native-wfs2-regression.log').open('wb') as log:p=subprocess.run([sys.executable,'-B',str(E/'workflow.py'),base,'native-wfs2-regression',auth['admin'],auth['reader']],stdout=log,stderr=subprocess.STDOUT)
assert p.returncode==0,'WFS2 failed; inspect log';print('Native WFS2 regression completed',flush=True)
with (E/'native-restart-concurrency.log').open('wb') as log:p=subprocess.run([sys.executable,'-B',str(E/'restart-concurrency.py')],stdout=log,stderr=subprocess.STDOUT)
assert p.returncode==0,'restart/concurrency failed';print('Restart and concurrent settings PASS',flush=True)
