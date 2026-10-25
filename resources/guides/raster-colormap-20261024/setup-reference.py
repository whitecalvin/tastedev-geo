import json,os,shutil,socket,subprocess
from pathlib import Path
r=Path('/mnt/data/build/tastegeo-raster-colormap-20261024');r.mkdir(parents=True,exist_ok=True);os.environ['TMPDIR']=str(r)
with socket.socket() as s:s.bind(('127.0.0.1',18983))
data=r/'reference-data'
if not data.exists():shutil.copytree('/mnt/data/build/tastegeo-style-scope-20261024/reference-data',data)
for ext in ['xml','sld']:shutil.copy2(r/('legend_rules.'+ext),data/'styles'/('legend_rules.'+ext))
for name in ['cm_fixture','cm_nan_fixture']:
 p=data/'coverages'/name;p.mkdir(parents=True,exist_ok=True);shutil.copy2(r/(name+'.tif'),p/(name+'.tif'))
tmp=r/'java-tmp';tmp.mkdir(exist_ok=True)
cmd=['/usr/lib/jvm/java-21-openjdk-amd64/bin/java','-Xmx1536m','-Djava.awt.headless=true','-Djava.io.tmpdir='+str(tmp),'-DGEOSERVER_DATA_DIR='+str(data),'-Djts.overlay=ng','-jar','start.jar','jetty.http.host=127.0.0.1','jetty.http.port=18983']
cwd='/mnt/data/build/tastegeo-map-interaction-20261023/runtime'
with (r/'reference.log').open('ab') as log:p=subprocess.Popen(cmd,cwd=cwd,env=os.environ.copy(),stdin=subprocess.DEVNULL,stdout=log,stderr=log,start_new_session=True)
(r/'process.json').write_text(json.dumps({'pid':p.pid,'command':cmd,'cwd':cwd}));print(json.dumps({'pid':p.pid,'port':18983}))
