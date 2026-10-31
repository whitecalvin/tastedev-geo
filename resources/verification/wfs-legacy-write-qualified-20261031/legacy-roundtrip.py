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

import math
assert call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':'COMPLETE'}})[0]==200
x=6378137*math.radians(127);y=6378137*math.log(math.tan(math.pi/4+math.radians(37)/2))
for version,crs,pos,case in [('1.0.0','EPSG:4326','127,37','gml2-xy'),('1.1.0','EPSG:4326','127 37','gml3-xy'),('1.1.0','urn:x-ogc:def:crs:EPSG:4326','37 127','gml3-urn-yx'),('1.0.0','EPSG:3857',f'{x},{y}','gml2-reproject'),('1.1.0','EPSG:3857',f'{x} {y}','gml3-reproject')]:
 marker='roundtrip-'+version+'-'+case
 position='<gml:coordinates>'+pos+'</gml:coordinates>' if version=='1.0.0' else '<gml:pos>'+pos+'</gml:pos>'
 xml=f'<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" xmlns:qa="urn:qa" xmlns:gml="http://www.opengis.net/gml" service="WFS" version="{version}"><wfs:Insert><qa:points><qa:name>{marker}</qa:name><qa:geom><gml:Point srsName="{crs}">{position}</gml:Point></qa:geom></qa:points></wfs:Insert></wfs:Transaction>'.encode()
 status,b=call('/wfs','POST',xml);d,_=record(version+'-'+case+'-insert',(status,b));root=ET.fromstring(b);ids=[e.get('fid') for e in root.iter() if e.tag.split('}')[-1]=='FeatureId'];assert len(ids)==1 and ids[0]!='none',d
 row=json.loads(sql(f"SELECT row_to_json(t) FROM (SELECT id,ST_X(geom) x,ST_Y(geom) y FROM {schema}.points WHERE name='{marker}' ORDER BY id DESC LIMIT1) t".replace('LIMIT1','LIMIT 1')))
 d['fidMatchesDb']=ids[0]=='points.'+str(row['id']);d['geometry']=[row['x'],row['y']];d['functionalPass']=d['fidMatchesDb'] and abs(row['x']-127)<1e-7 and abs(row['y']-37)<1e-7
 status,b=call('/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION='+version+'&TYPENAME=qa:points&FEATUREID='+ids[0]+'&OUTPUTFORMAT=application/json');data=json.loads(b);features=data.get('features',[]);d2={'status':status,'count':len(features),'fidMatches':len(features)==1 and features[0].get('id')==ids[0]};
 if features:d2['geometry']=features[0]['geometry']['coordinates']
 d2['functionalPass']=d2['status']==200 and d2['fidMatches'] and all(abs(a-b)<1e-7 for a,b in zip(d2.get('geometry',[]),[127,37]))
 cases.append({'case':version+'-'+case+'-get-by-fid','result':d2})
(E/(label+'.json')).write_text(json.dumps({'cases':cases,'count':len(cases),'functionalFailures':[c['case'] for c in cases if c['result'].get('functionalPass') is False]},ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(json.dumps({'count':len(cases),'functionalFailures':[c['case'] for c in cases if c['result'].get('functionalPass') is False]}))
