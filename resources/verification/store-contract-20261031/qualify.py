from pathlib import Path
import os,subprocess,sys,time
R=Path.cwd();E=Path(__file__).resolve().parent;deadline=time.monotonic()+1200
while not (E/'artifact.json').exists():
 assert time.monotonic()<deadline,'build artifact deadline; resume existing build, do not restart gates'
 time.sleep(1)
for name in ['native-verify','stop-owned','finalize']:
 with (E/(name+'-run.log')).open('wb') as f:p=subprocess.run([sys.executable,'-B',str(E/(name+'.py'))],env=dict(os.environ,PYTHONUTF8='1'),stdout=f,stderr=subprocess.STDOUT)
 print(name,p.returncode,flush=True)
 assert p.returncode==0,name
with (E/'roadmap.log').open('wb') as f:p=subprocess.run([sys.executable,'-B',str(R/'tools/product_roadmap.py'),'--source','D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver'],env=dict(os.environ,PYTHONUTF8='1'),stdout=f,stderr=subprocess.STDOUT)
print('roadmap',p.returncode,flush=True);assert p.returncode==0
