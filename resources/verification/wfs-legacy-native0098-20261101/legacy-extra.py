from pathlib import Path
import sys,json,base64,urllib.request,urllib.error,xml.etree.ElementTree as ET,subprocess
E=Path(__file__).resolve().parent;ROOT=Path.cwd();base=sys.argv[1];label=sys.argv[2];native=label.startswith('native');admin=sys.argv[3] if len(sys.argv)>3 else 'Basic '+base64.b64encode(b'admin:geoserver').decode();reader=sys.argv[4] if len(sys.argv)>4 else 'Basic '+base64.b64encode(b'reader:isolated-reader-only').decode();pg=json.loads((E/'database.json').read_text());schema='native' if native else 'reference';cases=[];bodies=E/(label+'-bodies');bodies.mkdir(exist_ok=False);cli=ROOT/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'
def sql(query):return subprocess.check_output([str(cli),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','life_owner','-d',pg['database'],'-c',query],text=True).strip()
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

assert call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':'COMPLETE'}})[0]==200
status,users=call('/rest/security/usergroup/users.json' if native else '/rest/security/usergroup/service/default/users.json')
if status!=200 or b'writer_two' not in users:
 status,_=call('/rest/security/usergroup/users' if native else '/rest/security/usergroup/service/default/users','POST',{'user':{'userName':'writer_two','password':'isolated-writer-two-password','enabled':True}});assert status in [200,201],status
role='administrator' if native else 'ADMIN'
if native:call('/rest/security/roles/role/'+role,'POST')
status,_=call('/rest/security/roles/role/'+role+'/user/writer_two','POST');assert status in [200,201],status
second='Basic '+base64.b64encode(b'writer_two:isolated-writer-two-password').decode()
sql(f"CREATE UNIQUE INDEX IF NOT EXISTS legacy_rollback_unique ON {schema}.points(name) WHERE name LIKE 'rollback-%'")
sql(f"INSERT INTO {schema}.points(id,name,geom) SELECT 8001,'rollback-existing',ST_SetSRID(ST_Point(127,37),4326) WHERE NOT EXISTS (SELECT1 FROM {schema}.points WHERE id=8001)".replace('SELECT1','SELECT 1'))
for version in ['1.0.0','1.1.0']:
 head=f'<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" xmlns:qa="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}" releaseAction="ALL">'
 def tx(content='',token=None):return (head+('<wfs:LockId>'+token+'</wfs:LockId>' if token else '')+content+'</wfs:Transaction>').encode()
 filt='<ogc:Filter><ogc:FeatureId fid="points.1"/></ogc:Filter>'
 def update(name):return '<wfs:Update typeName="qa:points"><wfs:Property><wfs:Name>name</wfs:Name><wfs:Value>'+name+'</wfs:Value></wfs:Property>'+filt+'</wfs:Update>'
 before=db();d,_=record(version+'-second-writer-authorized',call('/wfs','POST',tx(update('second-writer-'+version)),second));d['dbChanged']=db()!=before;d['functionalPass']=d['dbChanged']
 for op in ['LockFeature','GetFeatureWithLock']:
  d,token=record(version+'-'+op+'-kvp-lock-admin',call('/wfs?SERVICE=WFS&VERSION='+version+'&REQUEST='+op+'&TYPENAME=qa:points&FEATUREID=points.1&EXPIRY=2'))
  if token:record(version+'-'+op+'-kvp-release',call('/wfs','POST',tx(token=token)))
 tag='Lock';xml=f'<wfs:LockFeature xmlns:wfs="http://www.opengis.net/wfs" xmlns:qa="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}" expiry="1"><wfs:Lock typeName="qa:points">{filt}</wfs:Lock></wfs:LockFeature>'.encode()
 d,token=record(version+'-ownership-lock-admin',call('/wfs','POST',xml))
 if token:
  before=db()
  import time;time.sleep(2.2)
  held,_=record(version+'-before-foreign-release-still-held-after2s',call('/wfs','POST',tx(update('must-not-change')),second));held['dbChanged']=db()!=before;held['functionalPass']=not held['dbChanged']
  d,_=record(version+'-foreign-release-result',call('/wfs','POST',tx(token=token),second));d['dbChanged']=db()!=before
  import time;time.sleep(2.2)
  d,_=record(version+'-after2s-lock-still-blocks-other-writer',call('/wfs','POST',tx(update('must-not-change')),second));d['dbChanged']=db()!=before;d['functionalPass']=(not d['dbChanged']) if native else d['dbChanged']
  record(version+'-original-owner-release',call('/wfs','POST',tx(token=token)))
 before=db();ins=lambda name:'<wfs:Insert><qa:points><qa:name>'+name+'</qa:name></qa:points></wfs:Insert>'
 d,_=record(version+'-atomic-rollback-second-insert-fails',call('/wfs','POST',tx(ins('rollback-new-'+version)+ins('rollback-existing'))));d['dbChanged']=db()!=before;d['functionalPass']=not d['dbChanged']
 before=db();bad=tx(update('spoofed')).replace(b'xmlns:qa="urn:qa"',b'xmlns:qa="urn:foreign"');d,_=record(version+'-foreign-namespace-denied',call('/wfs','POST',bad));d['dbChanged']=db()!=before;d['functionalPass']=not d['dbChanged']
(E/(label+'.json')).write_text(json.dumps({'cases':cases,'count':len(cases),'functionalFailures':[c['case'] for c in cases if c['result'].get('functionalPass') is False]},ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(json.dumps({'count':len(cases),'functionalFailures':[c['case'] for c in cases if c['result'].get('functionalPass') is False]}))
