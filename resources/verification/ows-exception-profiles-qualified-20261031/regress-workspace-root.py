from pathlib import Path
import json,shutil,subprocess,sys
r=Path('resources/verification/ows-exception-profiles-20261031');
for script in ['verify-ownership-root.py','legacy-default-settings-root.py']:
 with (r/(script+'.log')).open('wb') as log:
  p=subprocess.run([sys.executable,'-B',str(r/script)],stdout=log,stderr=subprocess.STDOUT)
 assert p.returncode==0,script+' failed'
old=Path('resources/verification/ows-workspace-services-qualified-20261031');private=Path('resources/verification/ows-workspace-services-20261031')
for n in ['capture.py','defaults.py','defaults-enabled-global.py','links.py']:shutil.copyfile(old/n,r/('regression-'+n))
auth=json.loads((r/'native-root/auth.json').read_text());base=json.loads((r/'native-root-live.json').read_text())['baseUrl'];results=[]
for script,label,oracle in [('capture.py','workspace-root','reference-valid.json'),('defaults.py','defaults-root','reference-defaults-final.json'),('defaults-enabled-global.py','defaults-enabled-root','reference-defaults-enabled-global.json'),('links.py','links-root','reference-links.json')]:
 with (r/(label+'.log')).open('wb') as log:
  completed=subprocess.run([sys.executable,'-B',str(r/('regression-'+script)),base,label,auth['admin']],stdout=log,stderr=subprocess.STDOUT)
 assert completed.returncode==0,label+' failed; inspect log without credentials'
 e=json.loads((old/oracle).read_text('utf-8'))['cases'];a=json.loads((r/(label+'.json')).read_text('utf-8'))['cases']
 if script=='links.py':
  keys=['service','operation','pathSuffix','followStatus','followVersion'];e=[{k:c[k] for k in keys} for c in e];a=[{k:c[k] for k in keys} for c in a]
 else:e=[c['result'] for c in e];a=[c['result'] for c in a]
 comparisons=[{'index':i,'equal':x==y,'expected':x,'actual':y} for i,(x,y) in enumerate(zip(e,a,strict=True))]
 results.append({'group':label,'equal':sum(c['equal'] for c in comparisons),'different':sum(not c['equal'] for c in comparisons),'cases':comparisons})
 assert all(c['equal'] for c in comparisons),label
(r/'workspace-root-comparison.json').write_text(json.dumps({'groups':results,'equal':sum(c['equal'] for c in results),'different':sum(c['different'] for c in results),'oracleReuse':'Previous qualified request/response files preserved and rehashed; same pinned runtime inputs'},ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print('Workspace regression282 PASS')
