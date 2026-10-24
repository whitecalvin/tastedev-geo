import hashlib,json,subprocess,xml.etree.ElementTree as ET
from pathlib import Path
root=Path(__file__).parent;repo=root.parents[2];prior=repo/'resources/guides/map-remainder-20261023'
old=json.loads((prior/'sample-audit.json').read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
local=[]
for f in old['files']:
    path=f['file'];native=root/'native-data'/path.removeprefix('packaging/sample-data/')
    local.append({'file':path,'original':sha(repo/path),'native':sha(native),'expected':f['sha256']})
remote_code="""
import json,hashlib
from pathlib import Path
base=Path('/mnt/data/build/tastegeo-map-ui-isolation-20261024/reference-data')
runtime=Path('/mnt/data/build/tastegeo-map-interaction-20261023/runtime/webapps/geoserver/WEB-INF/lib')
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
print(json.dumps({'samples':{str(p.relative_to(base)):sha(p) for p in base.rglob('*') if p.is_file()},'jars':{p.name:sha(p) for p in runtime.rglob('*.jar')},'datastore':(base/'workspaces/ne/NaturalEarth/datastore.xml').read_text()}))
"""
p=subprocess.run(['ssh','-o','BatchMode=yes','-i','C:/Users/whitecalvin/.ssh/id_ed25519','whitecalvin@192.168.0.102',"mkdir -p /mnt/data/build/tastegeo-map-ui-isolation-20261024; TMPDIR=/mnt/data/build/tastegeo-map-ui-isolation-20261024 python3 -"],input=remote_code.encode(),capture_output=True,check=True)
remote=json.loads(p.stdout);unexpected=[];changed=[]
for f in old['files']:
    actual=remote['samples'].get(f['file'].removeprefix('packaging/sample-data/'))
    if actual != f.get('referenceRuntimeSha256',f['sha256']):
        changed.append(f['file'])
        if f['file']!='packaging/sample-data/workspaces/ne/NaturalEarth/datastore.xml':unexpected.append(f['file'])
def strip_date(xml):
    tree=ET.fromstring(xml)
    for item in tree.findall('dateModified'):tree.remove(item)
    for item in tree.iter():
        if item.attrib.get('key')=='dateModified':item.text='DATE'
    return ET.tostring(tree)
timestamp_only=strip_date((repo/'packaging/sample-data/workspaces/ne/NaturalEarth/datastore.xml').read_text(encoding='utf-8'))==strip_date(remote['datastore'])
if not timestamp_only:unexpected.append('datastore content beyond dateModified')
jar_old=json.loads((prior/'reference-jar-audit.json').read_text(encoding='utf-8'))['hashes'];jar_changed=[k for k in jar_old if jar_old[k]!=remote['jars'].get(k)]
result={'pass':all(x['original']==x['native']==x['expected'] for x in local) and not unexpected and not jar_changed,'sampleFiles':len(local),'local':local,'remoteChangesSincePrior':changed,'remoteUnexpected':unexpected,'datastoreTimestampOnly':timestamp_only,'jars':len(remote['jars']),'jarChanged':jar_changed}
(root/'input-audit.json').write_text(json.dumps(result,indent=2),encoding='utf-8');print(json.dumps({k:v for k,v in result.items() if k!='local'}));assert result['pass']
