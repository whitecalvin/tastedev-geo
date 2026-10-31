from pathlib import Path
import json,shutil,subprocess,sys
R=Path.cwd();E=Path(__file__).resolve().parent;OLD=R/'resources/verification/wfs-global-levels-20261031';Q=R/'resources/verification/wfs-global-levels-qualified-20261031'
for n in ['reference-results.json','reference-responses.zip','reference-probes.json','reference-probes.zip','reference-updates.json','reference-extra.json','reference-extra.zip','reference-configured-valid.json','reference-configured-valid.zip','reference-xml.json']:shutil.copyfile(Q/n,E/("reused-"+n))
for n in ['regression-capture-final.py','regression-native-configured-r4.py']:
 s=(OLD/n).read_text().replace('wfs-global-levels-20261031','ows-exception-profiles-20261031');
 for name in ['reference-results.json','reference-responses.zip','reference-probes.json','reference-probes.zip','reference-updates.json','reference-extra.json','reference-extra.zip','reference-configured-valid.json','reference-configured-valid.zip','reference-xml.json']:s=s.replace(name,'reused-'+name)
 (E/n).write_text(s)
exe=R/'artifacts/build/ows-exception-profiles-20261031/qualified-candidate/tastegeo-server.exe'
for script,label in [('regression-capture-final.py','common-qualified'),('regression-native-configured-r4.py','configured-qualified')]:
 with (E/(label+'.log')).open('wb') as log:p=subprocess.run([sys.executable,'-B',str(E/script),label,str(exe)],stdout=log,stderr=subprocess.STDOUT)
 assert p.returncode==0,label+' failed; inspect owned log';print(label,'PASS',flush=True)
