from pathlib import Path
import json,urllib.request,urllib.error,base64,xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;ROOT=Path.cwd();import sys
base=sys.argv[1];label=sys.argv[2];native=label.startswith('native');admin=sys.argv[3] if len(sys.argv)>3 else 'Basic '+base64.b64encode(b'admin:geoserver').decode();reader=sys.argv[4] if len(sys.argv)>4 else 'Basic '+base64.b64encode(b'reader:isolated-reader-only').decode();cases=[]
def call(path,method='GET',body=None,auth=admin):
 req=urllib.request.Request(base+path,data=json.dumps(body).encode() if body else None,method=method,headers={'Content-Type':'application/json','Authorization':auth})
 try:
  with urllib.request.urlopen(req,timeout=20) as v:return v.status,v.read(),v.headers.get('Content-Type')
 except urllib.error.HTTPError as e:return e.code,e.read(),e.headers.get('Content-Type')
for version in ['1.0.0','1.1.0']:
 for level in ['BASIC','TRANSACTIONAL','COMPLETE']:
  assert call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':level}})[0]==200
  for who,auth in [('admin',admin),('reader',reader)]:
   status,b,mime=call('/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION='+version,auth=auth);root=ET.fromstring(b);profile=[];bindings={};typeops=[]
   for e in root.iter():
    tag=e.tag.split('}')[-1];name=e.get('name') if tag=='Operation' else tag
    if tag=='Operations':
     typeops.extend((child.text if child.tag.split('}')[-1]=='Operation' else child.tag.split('}')[-1]) for child in e)
    if name in ['Transaction','LockFeature','GetFeatureWithLock']:
     profile.append(name);bindings[name]=sorted(set(c.tag.split('}')[-1] for c in e.iter() if c.tag.split('}')[-1] in ['Get','Post']))
   cases.append({'case':version+'-'+level+'-'+who,'result':{'status':status,'operations':sorted(set(profile)),'featureOperations':sorted(set(typeops)),'bindings':bindings,'mime':mime.split(';')[0] if mime else None}})
(E/(label+'.json')).write_text(json.dumps({'cases':cases,'count':len(cases),'scope':'Global operation profile, feature operation list and usable HTTP bindings; not all parameter/format claims'},indent=2)+'\n');print(json.dumps({'count':len(cases)}))
