from pathlib import Path
import sys,json,base64,urllib.request,urllib.error,xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;base=sys.argv[1];label=sys.argv[2];admin=sys.argv[3] if len(sys.argv)>3 else 'Basic '+base64.b64encode(b'admin:geoserver').decode();reader=sys.argv[4] if len(sys.argv)>4 else 'Basic '+base64.b64encode(b'reader:isolated-reader-only').decode();cases=[];bodies=E/(label+'-bodies');bodies.mkdir(exist_ok=True)
def call(path,method='GET',body=None,auth=admin):
 req=urllib.request.Request(base+path,data=json.dumps(body).encode() if isinstance(body,dict) else body,headers={'Authorization':auth,'Content-Type':'application/json' if isinstance(body,dict) else 'application/xml'},method=method)
 try:
  with urllib.request.urlopen(req,timeout=30) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
def rec(name,v):
 status,b=v;(bodies/(name+'.bin')).write_bytes(b);d={'status':status};token=None
 try:
  root=ET.fromstring(b);token=root.get('lockId')
  for e in root.iter():
   tag=e.tag.split('}')[-1]
   if tag=='LockId':token=e.text
   if tag in ['Exception','ServiceException']:d.update(error=e.get('exceptionCode') or e.get('code'),message=' '.join(''.join(e.itertext()).split()))
   if tag=='FeaturesLocked':d['lockedCount']=len(e)
  d['tokenPresent']=bool(token)
 except ET.ParseError:pass
 cases.append({'case':name,'result':d});return token
for level in ['BASIC','TRANSACTIONAL','COMPLETE']:
 call('/rest/services/wfs/settings.json','PUT',{'wfs':{'name':'WFS','enabled':True,'title':'Global policy','serviceLevel':level}})
 for who,auth in [('admin',admin),('reader',reader)]:
  token=rec(level+'-existing-lock-'+who,call('/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=LockFeature&TYPENAMES=qa:points&RESOURCEID=points.1&EXPIRY=1',auth=auth))
  if token:
   # Enable transactions to release the owned fixture lock immediately, then restore the level.
   call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':'COMPLETE'}})
   xml=f'<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0" lockId="{token}" releaseAction="ALL"/>'.encode()
   rec(level+'-release-'+who,call('/wfs','POST',xml,auth=auth))
   call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':level}})
(E/(label+'.json')).write_text(json.dumps({'cases':cases},ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(json.dumps(cases,ensure_ascii=False))
