"""Owned point round trips: strict CRS aliases must not change stored geometry."""
from pathlib import Path
import base64,hashlib,json,os,subprocess,urllib.request,urllib.error,urllib.parse
import xml.etree.ElementTree as ET
from xml.sax.saxutils import quoteattr
E=Path(__file__).resolve().parent
n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text());d=json.loads((E/'private/environment.json').read_text())
bases={'native':n['baseUrl'],'reference':r['baseUrl']}
headers={'native':{'Authorization':'Bearer '+a['admin'],'Content-Type':'application/xml'},'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':'application/xml'}}
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
snapshot=lambda:hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t').encode()).hexdigest()
baseline=snapshot();assert baseline==json.loads((E/'literal-edit-fixture.json').read_text())['originalTableSha256']
prefix='wfs2-axis-input-'+n['nativeSha256'][:8];target=E/(prefix+'.json');assert not target.exists()
result={'nativeSha256':n['nativeSha256'],'reference':r,'baselineSha256':baseline,'cases':[],'requests':[],'status':'RUNNING'}
def save():target.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def call(product,path,body=None):
 try:
  with urllib.request.urlopen(urllib.request.Request(bases[product]+path,data=body.encode() if body else None,headers=headers[product]),timeout=30) as response:status,raw=response.status,response.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 name=prefix+'-'+str(len(result['requests']))+'.bin';assert not(E/name).exists();(E/name).write_bytes(raw);result['requests'].append({'product':product,'path':path,'requestXml':body,'status':status,'body':name,'sha256':hashlib.sha256(raw).hexdigest()});save();return status,raw
def update(crs,pos):return '<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:q="urn:qa" service="WFS" version="2.0.0"><wfs:Update typeName="q:literal_assets"><wfs:Property><wfs:ValueReference>geom</wfs:ValueReference><wfs:Value><gml:Point srsName='+quoteattr(crs)+'><gml:pos>'+pos+'</gml:pos></gml:Point></wfs:Value></wfs:Property><fes:Filter><fes:ResourceId rid="literal_assets.a,b.7"/></fes:Filter></wfs:Update></wfs:Transaction>'
def ok(raw):return not any(e.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for e in ET.fromstring(raw).iter())
try:
 for crs,pos in [('EPSG:4326','127 37'),('urn:ogc:def:crs:EPSG::4326','37 127'),('urn:x-ogc:def:crs:EPSG:4326','37 127'),('http://www.opengis.net/def/crs/EPSG/0/4326','37 127'),('CRS:84','127 37'),('urn:ogc:def:crs:OGC:1.3:CRS84','127 37')]:
  case={'srsName':crs,'inputPos':pos}
  for product in bases:
   try:
    status,raw=call(product,'/ows',update(crs,pos))
    case[product]={'status':status,'accepted':ok(raw),'storedPoint':sql("SELECT ST_AsText(geom) FROM composite.literal_assets WHERE tenant='a,b' AND part=7")}
   finally:
    status,raw=call(product,'/ows',update('EPSG:4326','127 37'));assert status==200 and ok(raw),'Owned WFS cleanup failed'
    assert snapshot()==baseline,'Point round-trip cleanup did not restore original table'
  result['cases'].append(case);save()
 result.update(status='OBSERVED',finalSha256=snapshot());save()
 for case in result['cases']:print(json.dumps(case,ensure_ascii=False))
except Exception as ex:result.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex),finalSha256=snapshot());save();raise
