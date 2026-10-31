from pathlib import Path
import sys,json,base64,urllib.request,urllib.error,xml.etree.ElementTree as ET,subprocess,hashlib
E=Path(__file__).resolve().parent;ROOT=Path.cwd();base=sys.argv[1];label=sys.argv[2];native=label.startswith('native');admin=sys.argv[3] if len(sys.argv)>3 else 'Basic '+base64.b64encode(b'admin:geoserver').decode();reader=sys.argv[4] if len(sys.argv)>4 else 'Basic '+base64.b64encode(b'reader:isolated-reader-only').decode();pg=json.loads((E/'database.json').read_text());schema='native' if native else 'reference';cases=[];bodies=E/(label+'-bodies');bodies.mkdir(exist_ok=True)
def call(path,method='GET',body=None,auth=admin):
 h={'Content-Type':'application/json' if isinstance(body,dict) else 'application/xml'}
 if auth:h['Authorization']=auth
 req=urllib.request.Request(base+path,data=json.dumps(body).encode() if isinstance(body,dict) else body,headers=h,method=method)
 try:
  with urllib.request.urlopen(req,timeout=30) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
def db():
 v=subprocess.check_output([str(ROOT/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','wfs_owner','-d','postgres','-c',f"SELECT coalesce(json_agg(row_to_json(t)),'[]') FROM (SELECT id,name,ST_AsText(geom) geom FROM {schema}.points ORDER BY id) t"],text=True);return json.loads(v)
def rec(name,v,extra=None):
 status,b=v;(bodies/(name+'.bin')).write_bytes(b);d={'status':status};token=None
 try:
  if b.startswith(b'{'):
   obj=json.loads(b).get('wfs',{});d.update(serviceLevel=obj.get('serviceLevel'),enabled=obj.get('enabled'))
  else:
   root=ET.fromstring(b);token=root.get('lockId');ops=[]
   for e in root.iter():
    tag=e.tag.split('}')[-1]
    if tag=='LockId':token=e.text
    if tag in ['Exception','ServiceException']:d.update(error=e.get('exceptionCode') or e.get('code'),locator=e.get('locator'))
    if tag=='FeaturesLocked':d['lockedCount']=len(e)
    if tag in ['totalInserted','totalUpdated','totalDeleted']:d[tag]=int(e.text)
    op=e.get('name') if tag=='Operation' else tag
    if op in ['Transaction','LockFeature','GetFeatureWithLock']:ops.append(op)
   if 'caps' in name:d['operations']=sorted(set(ops))
   if 'lock' in name:d['tokenPresent']=bool(token)
 except (ET.ParseError,ValueError):pass
 if extra:d.update(extra)
 cases.append({'case':name,'result':d});(E/(label+'-progress.json')).write_text(json.dumps({'cases':cases},ensure_ascii=False,indent=2)+'\n',encoding='utf-8');return d,token
head='<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:qa="urn:qa" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0"'
def tx(content='',token=None):return (head+(' lockId="'+token+'" releaseAction="ALL"' if token else '')+'>'+content+'</wfs:Transaction>').encode()
def filt():return '<fes:Filter><fes:ResourceId rid="points.1"/></fes:Filter>'
def update(name):return '<wfs:Update typeName="qa:points"><wfs:Property><wfs:ValueReference>name</wfs:ValueReference><wfs:Value>'+name+'</wfs:Value></wfs:Property>'+filt()+'</wfs:Update>'
def level(value):
 d,_=rec(value+'-settings',call('/rest/services/wfs/settings.json','PUT',{'wfs':{'name':'WFS','enabled':True,'title':'Global policy','serviceLevel':value,'maxFeatures':100}}));assert d['status']==200,d
 d,_=rec(value+'-settings-read',call('/rest/services/wfs/settings.json'));assert d['serviceLevel']==value,d
for value in ['BASIC','TRANSACTIONAL','COMPLETE']:
 level(value)
 for version in ['1.0.0','1.1.0','2.0.0']:rec(value+'-caps-'+version,call('/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION='+version))
 for who,auth in [('admin',admin),('reader',reader),('anonymous',None)]:
  before=db();marker=value+'-'+who+'-workflow'
  insert='<wfs:Insert><qa:points><qa:name>'+marker+'</qa:name><qa:geom><gml:Point srsName="EPSG:4326"><gml:pos>127 37</gml:pos></gml:Point></qa:geom></qa:points></wfs:Insert>'
  d,_=rec(value+'-insert-'+who,call('/wfs','POST',tx(insert),auth));after=db();changed=after!=before;d['dbChanged']=changed;assert changed==(value!='BASIC' and who=='admin'),d
  before=after;d,_=rec(value+'-update-'+who,call('/wfs','POST',tx(update(marker)),auth));after=db();changed=after!=before;d['dbChanged']=changed;assert changed==(value!='BASIC' and who=='admin'),d
  # Select the preserved seed by feature ID, covering delete authorization without depending on inserted IDs.
  before=after;d,_=rec(value+'-delete-'+who,call('/wfs','POST',tx('<wfs:Delete typeName="qa:points">'+filt()+'</wfs:Delete>'),auth));after=db();changed=after!=before;d['dbChanged']=changed;assert changed==(value!='BASIC' and who=='admin'),d
  # Restore only our owned seed via fixture SQL for the next independent case.
  if changed:subprocess.run([str(ROOT/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-q','-h','127.0.0.1','-p',str(pg['port']),'-U','wfs_owner','-d','postgres','-c',f"INSERT INTO {schema}.points VALUES(1,'seed',ST_SetSRID(ST_Point(127,37),4326))"],check=True,stdout=subprocess.DEVNULL)
 for operation in ['LockFeature','GetFeatureWithLock']:
  for who,auth in [('admin',admin),('reader',reader)]:
   xml=('<wfs:GetFeatureWithLock xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:qa="urn:qa" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0" expiry="120"><wfs:Query typeNames="qa:points">'+filt()+'</wfs:Query></wfs:GetFeatureWithLock>').encode()
   result=call('/wfs','POST',xml,auth) if operation=='GetFeatureWithLock' else call('/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST='+operation+'&TYPENAMES=qa:points&RESOURCEID=points.1&EXPIRY=120',auth=auth)
   d,token=rec(value+'-'+operation+'-lock-'+who,result)
   if who=='admin':assert token and not d.get('error'),d
   else:assert not token,d
   if token:
    before=db();d,_=rec(value+'-'+operation+'-write-without-lock',call('/wfs','POST',tx(update('must-not-write'))));d['dbChanged']=db()!=before;assert not d['dbChanged'],d
    level('COMPLETE');d,_=rec(value+'-'+operation+'-release',call('/wfs','POST',tx(token=token),auth));assert not d.get('error'),d
    level(value)
 before=db();d,_=rec(value+'-reader-settings-denied',call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':'COMPLETE'}},reader));assert d['status'] in [401,403],d
 d,_=rec(value+'-after-denied-settings',call('/rest/services/wfs/settings.json'));assert d['serviceLevel']==value
 assert db()==before
out={'cases':cases,'count':len(cases),'dbOwnership':{'schema':schema,'loopback':True},'pass':True}
(E/(label+'.json')).write_text(json.dumps(out,ensure_ascii=False,indent=2)+'\n',encoding='utf-8');print(json.dumps({'cases':len(cases),'pass':True}))
