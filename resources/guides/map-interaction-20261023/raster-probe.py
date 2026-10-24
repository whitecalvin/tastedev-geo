"""Use the already compiled public CoverageProbe on isolated development 102."""
import json
from pathlib import Path
import subprocess
import sys

repo = Path(__file__).resolve().parents[3]
raw = repo / 'resources/verification/map-interaction-20261023'
plans = json.loads((raw / 'plan.json').read_text('utf-8'))
sources = {
    'nurc:Arc_Sample': ('coverages/arc_sample/precip30min.tif', 'rain.sld'),
    'nurc:Img_Sample': ('coverages/img_sample/usa.tif', 'raster.sld'),
    'sf:sfdem': ('data/sf/sfdem.tif', 'dem.sld'),
    'nurc:Pk50095': ('coverages/img_sample/Pk50095.tif', 'raster.sld'),
}
for case in sys.argv[1:]:
    entry = next(p for p in plans if p['id'] == case)
    source, style = sources[entry['name']]
    script = '''import os,subprocess,json
from pathlib import Path
r=Path('/mnt/data/build/tastegeo-map-interaction-20261023');os.environ['TMPDIR']=str(r)
(r/'diagnostics').mkdir(exist_ok=True)
q=json.loads(%r)
a=[str(r/'reference-data'/%r)]+q['BBOX'].split(',')+[q['WIDTH'],q['HEIGHT'],str(r/'reference-data/styles'/%r),str(r/'diagnostics'/%r)]
c=['/usr/lib/jvm/java-21-openjdk-amd64/bin/java','-Djava.awt.headless=true','-Djava.io.tmpdir='+str(r/'java-tmp'),'-cp',str(r/'runtime/webapps/geoserver/WEB-INF/lib/*')+':'+str(r),'CoverageProbe']+a
p=subprocess.run(c,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True);print(p.stdout);print('exit',p.returncode)
''' % (json.dumps(entry['query']), source, style, case + '-probe.png')
    command = ['C:/Windows/System32/OpenSSH/ssh.exe', '-T', '-o', 'BatchMode=yes', '-i',
               'C:/Users/whitecalvin/.ssh/id_ed25519', 'whitecalvin@192.168.0.102',
               'TMPDIR=/mnt/data/build/tastegeo-map-interaction-20261023 python3 -']
    result = subprocess.run(command, input=script, text=True, encoding='utf-8',
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    (raw / (case + '-coverage-probe.log')).write_text(result.stdout, 'utf-8')
    print(case, result.stdout[-1800:])
