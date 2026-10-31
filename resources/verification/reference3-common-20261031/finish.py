from pathlib import Path
import os,subprocess,sys,time
R=Path.cwd();E=Path(__file__).resolve().parent;deadline=time.monotonic()+1200
while not (E/'native-gates-final.json').exists():
 assert time.monotonic()<deadline,'Native gate wait deadline; resume existing failed gate, do not restart completed gates'
 time.sleep(1)
with (E/'finalize-run.log').open('wb') as f:p=subprocess.run([sys.executable,'-B',str(E/'finalize.py')],env=dict(os.environ,PYTHONUTF8='1'),stdout=f,stderr=subprocess.STDOUT)
print('finalize',p.returncode,flush=True);assert p.returncode==0
with (E/'roadmap.log').open('wb') as f:p=subprocess.run([sys.executable,'-B',str(R/'tools/product_roadmap.py'),'--source','D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver'],env=dict(os.environ,PYTHONUTF8='1'),stdout=f,stderr=subprocess.STDOUT)
print('roadmap',p.returncode,flush=True);assert p.returncode==0
