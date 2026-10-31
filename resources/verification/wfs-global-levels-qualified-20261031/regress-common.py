from pathlib import Path
import shutil,re,subprocess,sys,json
r=Path('resources/verification/wfs-global-levels-20261031');old=Path('resources/verification/ows-workspace-services-qualified-20261031')
for n in ['reference-results.json','reference-responses.zip','reference-probes.json','reference-probes.zip','reference-updates.json','reference-extra.json','reference-extra.zip','reference-configured-valid.json','reference-configured-valid.zip','reference-xml.json']:
 assert (old/n).is_file(),n;shutil.copyfile(old/n,r/n)
for script,label in [('capture-final.py','common-regression'),('native-configured-r4.py','configured-regression')]:
 shutil.copyfile(old/script,r/('regression-'+script))
 with (r/(label+'.log')).open('wb') as log:
  completed=subprocess.run([sys.executable,'-B',str(r/('regression-'+script)),label,'artifacts/build/wfs-global-levels-20261031/tastegeo-server.exe'],stdout=log,stderr=subprocess.STDOUT)
 assert completed.returncode==0,label+' failed; see owned log'
print('Common168 and configured117 regression completed; inspect exact results')
