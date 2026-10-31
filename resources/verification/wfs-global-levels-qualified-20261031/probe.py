from pathlib import Path
import json,base64,urllib.request,urllib.error,xml.etree.ElementTree as ET,sys
R=Path(__file__).resolve().parent;base=sys.argv[1];label=sys.argv[2]
admin=sys.argv[3] if len(sys.argv)>3 else 'Basic '+base64.b64encode(b'admin:geoserver').decode()
reader=sys.argv[4] if len(sys.argv)>4 else 'Basic '+base64.b64encode(b'reader:isolated-reader-only').decode()
bodydir=R/(label+'-bodies');bodydir.mkdir(exist_ok=True);cases=[]
def call(path,method='GET',body=None,auth=admin,mime='application/json'):
 h={'Content-Type':mime}
 if auth:h['Authorization']=auth
 req=urllib.request.Request(base+path,data=json.dumps(body).encode() if isinstance(body,dict) else body,headers=h,method=method)
 try:
  with urllib.request.urlopen(req,timeout=30) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
def record(name,v,kind='ows'):
 status,b=v;(bodydir/(name+'.bin')).write_bytes(b)
 out={'status':status}
 try:
  if kind=='rest':
   d=json.loads(b).get('wfs',{});out.update(serviceLevel=d.get('serviceLevel'),enabled=d.get('enabled'))
  else:
   root=ET.fromstring(b);exceptions=[e for e in root.iter() if e.tag.split('}')[-1] in ['Exception','ServiceException']]
   if exceptions:out.update(error=exceptions[0].get('exceptionCode') or exceptions[0].get('code'),locator=exceptions[0].get('locator'),message=' '.join(''.join(exceptions[0].itertext()).split()))
   if kind=='caps':
    operations={e.get('name') for e in root.iter() if e.tag.split('}')[-1]=='Operation'}
    operations.update(e.tag.split('}')[-1] for e in root.iter() if e.tag.split('}')[-1] in ['Transaction','LockFeature','GetFeatureWithLock'])
    out['operations']=sorted(operations & {'Transaction','LockFeature','GetFeatureWithLock'})
   if kind=='tx':out['totals']={e.tag.split('}')[-1]:e.text for e in root.iter() if e.tag.split('}')[-1] in ['totalInserted','totalUpdated','totalDeleted']}
   if kind=='lock':out['locked']=any(e.tag.split('}')[-1]=='FeaturesLocked' and len(e)>0 for e in root.iter());out['lockIdPresent']=bool(root.get('lockId') or any(e.tag.split('}')[-1]=='LockId' and e.text for e in root.iter()))
 except (ValueError,ET.ParseError):out['nonXmlOrJson']=True
 cases.append({'case':name,'result':out});return out
for level in ['BASIC','TRANSACTIONAL','COMPLETE']:
 record(level+'-put',call('/rest/services/wfs/settings.json','PUT',{'wfs':{'name':'WFS','enabled':True,'title':'Global policy','serviceLevel':level,'maxFeatures':100}}),'rest')
 record(level+'-read',call('/rest/services/wfs/settings.json'),'rest')
 for version in ['1.0.0','1.1.0','2.0.0']:
  record(level+'-caps-'+version,call('/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION='+version),'caps')
 # No data selected: LockFeature releases without a persistent lock that could affect next case.
 for who,auth in [('admin',admin),('reader',reader),('anonymous',None)]:
  ns='http://www.opengis.net/wfs/2.0';xml=f'<wfs:Transaction xmlns:wfs="{ns}" xmlns:qa="urn:qa" xmlns:gml="http://www.opengis.net/gml/3.2" service="WFS" version="2.0.0"><wfs:Insert><qa:points><qa:name>{level}-{who}</qa:name><qa:geom><gml:Point srsName="EPSG:4326"><gml:pos>127 37</gml:pos></gml:Point></qa:geom></qa:points></wfs:Insert></wfs:Transaction>'.encode()
  record(level+'-insert-'+who,call('/wfs','POST',xml,auth,'application/xml'),'tx')
  # Query only a nonexistent feature to measure policy without leaving locks held.
  record(level+'-lock-'+who,call('/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=LockFeature&TYPENAMES=qa:points&RESOURCEID=points.999999',auth=auth),'lock')
  record(level+'-read-features-'+who,call('/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=qa:points&COUNT=1',auth=auth))
(R/(label+'.json')).write_text(json.dumps({'cases':cases},ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(json.dumps(cases,ensure_ascii=False))
