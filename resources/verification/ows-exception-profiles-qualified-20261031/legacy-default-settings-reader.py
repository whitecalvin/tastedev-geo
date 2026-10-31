from pathlib import Path
import json,urllib.request,urllib.error,xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;live=json.loads((E/'native-reader-live.json').read_text());base=live['baseUrl'];auth=json.loads((E/'native-reader/auth.json').read_text())['admin'];reference=json.loads((E/'reference-legacy-default-settings-probe.json').read_text())['cases'];cases=[]
def call(path,body=None,mime='application/json',method=None):
 req=urllib.request.Request(base+path,data=body,method=method,headers={'Authorization':auth,'Content-Type':mime})
 try:
  with urllib.request.urlopen(req,timeout=20) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
p='/rest/services/wfs/settings.json'
try:
 for c in reference:
  assert call(p,json.dumps({'wfs':{'disabledVersions':{'org.geotools.util.Version':[{'version':v} for v in c['disabled']]}}}).encode(),method='PUT')[0]==200
  status,b=call('/wfs',c['request'].encode(),'application/xml');root=ET.fromstring(b);actual={'status':status,'root':root.tag,'version':root.get('version'),'errors':[dict(x.attrib) for x in root.iter() if x.tag.endswith('Exception')]};expected={k:c[k] for k in actual};cases.append({'disabled':c['disabled'],'request':c['request'],'expected':expected,'actual':actual,'equal':actual==expected})
finally:
 assert call(p,b'{"wfs":{"disabledVersions":{"org.geotools.util.Version":[]}}}',method='PUT')[0]==200
 status,b=call(p);assert status==200;setting=json.loads(b)['wfs'].get('disabledVersions');assert setting in [None,{},[],{'org.geotools.util.Version':[]}]
(E/'legacy-default-settings-reader.json').write_text(json.dumps({'cases':cases,'equal':sum(c['equal'] for c in cases),'different':sum(not c['equal'] for c in cases),'nativeSha256':live['exeSha256'],'restoredEmptyListReadback':True},indent=2)+'\n');assert all(c['equal'] for c in cases);print('Legacy default/configured XML6 PASS')
