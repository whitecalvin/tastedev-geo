"""Read-only hash audit of original, local copy and isolated reference samples."""
import hashlib
import json
from pathlib import Path
import shlex
import subprocess

repo = Path(__file__).resolve().parents[3]
raw = repo / 'resources/verification/map-interaction-20261023'
guide = repo / 'resources/guides/map-remainder-20261023'
previous = json.loads((repo/'resources/guides/render-parity-20261023/input-manifest.json').read_text('utf-8'))['sample']
original = repo/'packaging/sample-data'
files = sorted(p for p in original.rglob('*') if p.is_file())
digest = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
rows = [{'file':p.relative_to(repo).as_posix(),'sha256':digest(p)} for p in files]
old = {'packaging/sample-data/'+r['file'].replace('\\','/'):r['original'] for r in previous}
original_changed = [r['file'] for r in rows if old.get(r['file'])!=r['sha256']]
local_changed = [r['file'] for r in rows if digest(raw/'native-data'/Path(r['file']).relative_to('packaging/sample-data'))!=r['sha256']]
program = '''import hashlib,json,os,pathlib,sys,xml.etree.ElementTree as ET
r=pathlib.Path('/mnt/data/build/tastegeo-map-interaction-20261023/reference-data')
os.environ['TMPDIR']=str(r.parent)
files=json.load(sys.stdin)
metadata=[]
for root in [r.parent/'data',r]:
 x=ET.parse(root/'workspaces/ne/NaturalEarth/datastore.xml')
 for n in x.getroot().findall('dateModified'): x.getroot().remove(n)
 metadata.append(ET.tostring(x.getroot()))
print(json.dumps({'runtime':{f:hashlib.sha256((r/f).read_bytes()).hexdigest() for f in files},
 'pristine':{f:hashlib.sha256((r.parent/'data'/f).read_bytes()).hexdigest() for f in files},
 'datastoreTimestampOnly':metadata[0]==metadata[1]}))'''
names = [p.relative_to(original).as_posix() for p in files]
remote = subprocess.run(['C:/Windows/System32/OpenSSH/ssh.exe','-i','C:/Users/whitecalvin/.ssh/id_ed25519',
    '-o','BatchMode=yes','whitecalvin@192.168.0.102','TMPDIR=/mnt/data/build/tastegeo-map-remainder-20261023 python3 -c '+shlex.quote(program)],
    input=json.dumps(names),text=True,capture_output=True,check=True)
remote_report = json.loads(remote.stdout)
remote_hashes = remote_report['runtime']
remote_changed = [r['file'] for r,n in zip(rows,names) if remote_hashes[n]!=r['sha256']]
pristine_changed = [r['file'] for r,n in zip(rows,names) if remote_report['pristine'][n]!=r['sha256']]
allowed = {'packaging/sample-data/data/nyc/giant_polygon.qix','packaging/sample-data/data/nyc/poly_landmarks.qix'}
if remote_report['datastoreTimestampOnly']:
    allowed.add('packaging/sample-data/workspaces/ne/NaturalEarth/datastore.xml')
unexpected = sorted(set(remote_changed)-allowed)
report = {'status':'PASS' if not(original_changed or local_changed or pristine_changed or unexpected) else 'FAIL',
    'originalFiles':len(rows),'originalChanged':original_changed,'localCopyChanged':local_changed,
    'remotePristineChanged':pristine_changed,'referenceRuntimeChanges':remote_changed,
    'referenceUnexpectedChanges':unexpected,'referenceDatastoreTimestampOnly':remote_report['datastoreTimestampOnly'],
    'referenceRuntimeNote':'GeoServer regenerated two QIX indexes and updated datastore dateModified; original and pristine copies retained.',
    'files':[{**row,'referenceRuntimeSha256':remote_hashes[name]} for row,name in zip(rows,names)]}
(guide/'sample-audit.json').write_text(json.dumps(report,indent=2)+'\n','utf-8')
print(json.dumps({k:v for k,v in report.items() if k!='files'}))
assert report['status']=='PASS'
