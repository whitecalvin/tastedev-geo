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
for version in ['1.0.0','1.1.0']:
 head=f'<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" xmlns:qa="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}" releaseAction="ALL">'
 filt='<ogc:Filter><ogc:FeatureId fid="points.1"/></ogc:Filter>'
 def update(name):return '<wfs:Update typeName="qa:points"><wfs:Property><wfs:Name>name</wfs:Name><wfs:Value>'+name+'</wfs:Value></wfs:Property>'+filt+'</wfs:Update>'
 for op in ['LockFeature','GetFeatureWithLock']:
  prefix=version+'-'+op;tag='Lock' if op=='LockFeature' else 'Query'
  body=f'<wfs:{op} xmlns:wfs="http://www.opengis.net/wfs" xmlns:qa="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}" expiry="2"><wfs:{tag} typeName="qa:points">{filt}</wfs:{tag}></wfs:{op}>'.encode()
  before=db();denied,token=record(prefix+'-anonymous-denied',call('/wfs','POST',body,None));assert not token and before==db();denied['dataUnchanged']=True
  d,token=record(prefix+'-owner-lock',call('/wfs','POST',body));assert token and d.get('error') is None
  marker='owner-committed-'+prefix
  tx=(head+'<wfs:LockId>'+token+'</wfs:LockId>'+update(marker)+'</wfs:Transaction>').encode()
  d,_=record(prefix+'-owner-token-commit',call('/wfs','POST',tx));rows=db();assert any(r['id']==1 and r['name']==marker for r in rows) and d.get('error') is None;d['actualRowCommitted']=True
  # A second tokenless request proves the ALL lock was released after commit.
  marker='after-release-'+prefix
  d,_=record(prefix+'-after-commit-tokenless-write',call('/wfs','POST',(head+update(marker)+'</wfs:Transaction>').encode()));assert any(r['id']==1 and r['name']==marker for r in db()) and d.get('error') is None;d['lockReleasedByCommit']=True
(E/(label+'.json')).write_text(json.dumps({'cases':cases,'count':len(cases),'pass':True},indent=2)+'\n');print(label,len(cases),'PASS')
