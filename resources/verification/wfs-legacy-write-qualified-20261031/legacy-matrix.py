from pathlib import Path
import sys,json,base64,urllib.request,urllib.error,xml.etree.ElementTree as ET,subprocess
E=Path(__file__).resolve().parent;ROOT=Path.cwd();base=sys.argv[1];label=sys.argv[2];native=label.startswith('native');admin=sys.argv[3] if len(sys.argv)>3 else 'Basic '+base64.b64encode(b'admin:geoserver').decode();reader=sys.argv[4] if len(sys.argv)>4 else 'Basic '+base64.b64encode(b'reader:isolated-reader-only').decode();pg=json.loads((E/'database.json').read_text());schema='native' if native else 'reference';cases=[];bodies=E/(label+'-bodies');bodies.mkdir(exist_ok=False);cli=ROOT/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'
def sql(query):return subprocess.check_output([str(cli),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','wfs_owner','-d','postgres','-c',query],text=True).strip()
def db():return json.loads(sql(f"SELECT coalesce(json_agg(row_to_json(t)),'[]') FROM (SELECT id,name,ST_AsText(geom) geom FROM {schema}.points ORDER BY id) t"))
def call(path,method='GET',body=None,auth=admin):
 h={'Content-Type':'application/json' if isinstance(body,dict) else 'application/xml'}
 if auth:h['Authorization']=auth
 req=urllib.request.Request(base+path,data=json.dumps(body).encode() if isinstance(body,dict) else body,headers=h,method=method)
 try:
  with urllib.request.urlopen(req,timeout=30) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
def record(name,v):
 status,b=v;(bodies/(name+'.bin')).write_bytes(b);d={'status':status};token=None
 try:
  root=ET.fromstring(b);d.update(root=root.tag);token=root.get('lockId');ops=set()
  for e in root.iter():
   tag=e.tag.split('}')[-1]
   if tag=='LockId':token=e.text
   if tag in ['Exception','ServiceException']:d.update(error=e.get('exceptionCode') or e.get('code'),locator=e.get('locator'),message=' '.join(''.join(e.itertext()).split()))
   if tag in ['totalInserted','totalUpdated','totalDeleted']:d[tag]=int(e.text)
   op=e.get('name') if tag=='Operation' else tag
   if op in ['Transaction','LockFeature','GetFeatureWithLock']:ops.add(op)
   if tag=='FeaturesLocked':d['lockedCount']=len(e)
   if tag=='SUCCESS':d['success']=True
  if '-caps-' in name:d['operations']=sorted(ops)
  if '-lock-' in name:d['tokenPresent']=bool(token)
 except (ET.ParseError,ValueError):pass
 cases.append({'case':name,'result':d});(E/(label+'-progress.json')).write_text(json.dumps({'cases':cases},ensure_ascii=False,indent=2)+'\n',encoding='utf-8');return d,token
for version in ['1.0.0','1.1.0']:
 for level in ['BASIC','TRANSACTIONAL','COMPLETE']:
  settings={'wfs':{'name':'WFS','enabled':True,'title':'Legacy policy','serviceLevel':level,'maxFeatures':100}}
  assert call('/rest/services/wfs/settings.json','PUT',settings)[0]==200
  prefix=version+'-'+level;record(prefix+'-caps-admin',call('/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION='+version))
  head=f'<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" xmlns:qa="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" xmlns:gml="http://www.opengis.net/gml" service="WFS" version="{version}" releaseAction="ALL">'
  def tx(content='',token=None):return (head+('<wfs:LockId>'+token+'</wfs:LockId>' if token else '')+content+'</wfs:Transaction>').encode()
  filt='<ogc:Filter><ogc:FeatureId fid="points.1"/></ogc:Filter>'
  def update(name):return '<wfs:Update typeName="qa:points"><wfs:Property><wfs:Name>name</wfs:Name><wfs:Value>'+name+'</wfs:Value></wfs:Property>'+filt+'</wfs:Update>'
  for who,auth in [('admin',admin),('reader',reader),('anonymous',None)]:
   marker=prefix+'-'+who
   pos='<gml:coordinates>127,37</gml:coordinates>' if version=='1.0.0' else '<gml:pos>127 37</gml:pos>'
   insert='<wfs:Insert><qa:points><qa:name>'+marker+'</qa:name><qa:geom><gml:Point srsName="EPSG:4326">'+pos+'</gml:Point></qa:geom></qa:points></wfs:Insert>'
   for action,content in [('insert',insert),('update',update(marker)),('delete','<wfs:Delete typeName="qa:points">'+filt+'</wfs:Delete>')]:
    before=db();d,_=record(prefix+'-'+action+'-'+who,call('/wfs','POST',tx(content),auth));after=db();d['dbChanged']=after!=before;d['expectedDbChange']=level!='BASIC' and who=='admin';d['functionalPass']=d['dbChanged']==d['expectedDbChange']
    if action=='insert' and d['dbChanged']:d['insertedGeometry']=[x['geom'] for x in after if x['name']==marker and x['id'] not in {v['id'] for v in before}]
    if action=='delete' and d['dbChanged']:sql(f"INSERT INTO {schema}.points VALUES(1,'seed',ST_SetSRID(ST_Point(127,37),4326))")
  for op in ['LockFeature','GetFeatureWithLock']:
   for who,auth in [('admin',admin),('reader',reader)]:
    querytag='Lock' if op=='LockFeature' else 'Query'
    xml=f'<wfs:{op} xmlns:wfs="http://www.opengis.net/wfs" xmlns:qa="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}" expiry="2"><wfs:{querytag} typeName="qa:points">{filt}</wfs:{querytag}></wfs:{op}>'.encode()
    d,token=record(prefix+'-'+op+'-lock-'+who,call('/wfs','POST',xml,auth))
    if token:
     before=db();d2,_=record(prefix+'-'+op+'-tokenless-write',call('/wfs','POST',tx(update('must-not-change'))));d2['dbChanged']=db()!=before;d2['functionalPass']=not d2['dbChanged']
     assert call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':'COMPLETE'}})[0]==200
     record(prefix+'-'+op+'-release',call('/wfs','POST',tx(token=token),auth))
     assert call('/rest/services/wfs/settings.json','PUT',settings)[0]==200
  (E/(label+'-progress.json')).write_text(json.dumps({'cases':cases},ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
(E/(label+'.json')).write_text(json.dumps({'cases':cases,'count':len(cases),'functionalFailures':[c['case'] for c in cases if c['result'].get('functionalPass') is False],'scope':'Legacy explicit CRUD, lock XML, selected response and actual owned DB states'},ensure_ascii=False,indent=2)+'\n',encoding='utf-8');print(json.dumps({'count':len(cases),'functionalFailures':[c['case'] for c in cases if c['result'].get('functionalPass') is False]}))
