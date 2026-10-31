from pathlib import Path
import sys,subprocess,json,time,urllib.request,urllib.error,hashlib,concurrent.futures,xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;state=E/'native-final';auth=json.loads((state/'auth.json').read_text());base=json.loads((E/'native-final-live.json').read_text())['baseUrl'];cases=[]
def call(path,method='GET',body=None,who='admin'):
 req=urllib.request.Request(base+path,data=json.dumps(body).encode() if body is not None else None,headers={'Authorization':auth[who],'Content-Type':'application/json'},method=method)
 try:
  with urllib.request.urlopen(req,timeout=20) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
for level in ['BASIC','TRANSACTIONAL','COMPLETE']:
 assert call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':level}})[0]==200
 before=hashlib.sha256((state/'runtime.json').read_bytes()).hexdigest()
 assert call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':'INVALID'}})[0]==400
 assert call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':'COMPLETE'}},'reader')[0]==403
 assert before==hashlib.sha256((state/'runtime.json').read_bytes()).hexdigest()
 marker=state/'restarted.json';old=marker.read_bytes() if marker.exists() else None;(state/'restart').touch()
 for _ in range(80):
  try:
   if marker.exists() and marker.read_bytes()!=old:
    status,b=call('/rest/services/wfs/settings.json')
    if status==200 and json.loads(b)['wfs']['serviceLevel']==level:break
  except OSError:pass
  time.sleep(.25)
 else:raise RuntimeError('Owned restart failed')
 cases.append({'case':level+'-invalid-reader-no-state-change-restart-preserved','pass':True})
 # Missing local override must use the same global execution policy.
 assert call('/rest/services/wfs/workspaces/qa/settings.json')[0]==404
 assert call('/qa/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetCapabilities')[0]==200
 cases.append({'case':level+'-virtual-global-fallback','pass':True})
def race(i):
 if i%3==0:
  assert call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':['BASIC','TRANSACTIONAL','COMPLETE'][i%7%3]}})[0]==200
 else:
  status,b=call('/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetCapabilities');assert status==200
  root=ET.fromstring(b);ops={e.get('name') for e in root.iter() if e.tag.split('}')[-1]=='Operation'}
  profile=ops & {'Transaction','LockFeature','GetFeatureWithLock'}
  assert profile in [set(),{'Transaction'},{'Transaction','LockFeature','GetFeatureWithLock'}],profile
with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:list(pool.map(race,range(60)))
cases.append({'case':'concurrent-settings60-no-torn-operation-profile','pass':True})
(E/'native-restart-concurrency.json').write_text(json.dumps({'cases':cases,'pass':True},indent=2)+'\n');print('Restart/invalid/permission/fallback/concurrency checks PASS')
