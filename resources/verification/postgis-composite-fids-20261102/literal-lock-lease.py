"""Acquire a real WFS 2.0 fixture lease, without exposing its token."""
from pathlib import Path
import argparse,hashlib,json,urllib.request,xml.etree.ElementTree as ET
from xml.sax.saxutils import quoteattr

E=Path(__file__).resolve().parent
parser=argparse.ArgumentParser()
parser.add_argument('--expiry',type=int,default=30)
parser.add_argument('--name',default='literal-lock-lease')
args=parser.parse_args()
assert args.expiry in (30,120) and args.name.replace('-','').isalnum()
assert not (E/(args.name+'.json')).exists(), 'Preserve prior lease evidence'
live=json.loads((E/'native-live.json').read_text())
auth=json.loads((E/'private/native/auth.json').read_text())
fixture=json.loads((E/'literal-crash-fixture.json').read_text(encoding='utf-8'))
assert live['baseUrl'].startswith('http://127.0.0.1:')
headers={'Authorization':'Bearer '+auth['admin'],'Content-Type':'application/xml'}
with urllib.request.urlopen(urllib.request.Request(live['baseUrl']+'/rest/namespaces/qa.json',headers=headers)) as r:
    namespace=json.load(r)['namespace']['uri']
xml=f'<wfs:LockFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:q={quoteattr(namespace)} service="WFS" version="2.0.0" expiry="{args.expiry}" lockAction="ALL"><wfs:Query typeNames="q:literal_default_assets"><fes:Filter><fes:ResourceId rid={quoteattr(fixture["id"])}/></fes:Filter></wfs:Query></wfs:LockFeature>'
with urllib.request.urlopen(urllib.request.Request(live['baseUrl']+'/wfs',data=xml.encode(),headers=headers)) as r:
    raw=r.read();status=r.status
root=ET.fromstring(raw)
assert root.tag.endswith('LockFeatureResponse') and root.attrib.get('lockId')
assert any(e.attrib.get('rid')==fixture['id'] for e in root.iter()), 'Must lock the exact literal FID'
(E/('private/'+args.name+'-response.xml')).write_bytes(raw)
record={'status':status,'nativeSha256':live['nativeSha256'],'nativePid':live['pid'],'exactId':fixture['id'],'requestedExpirySeconds':args.expiry,'tokenSha256':hashlib.sha256(root.attrib['lockId'].encode()).hexdigest(),'responseSha256':hashlib.sha256(raw).hexdigest()}
(E/(args.name+'.json')).write_text(json.dumps(record,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(f'Exact literal feature locked for {args.expiry} seconds; token retained privately')
