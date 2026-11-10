"""Protocol-specific GML2/GML3 point updates; restore each owned mutation immediately."""
from pathlib import Path
import base64,hashlib,json,os,subprocess,urllib.request,urllib.error,urllib.parse
from xml.sax.saxutils import quoteattr
import xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent
n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text());d=json.loads((E/'private/environment.json').read_text())
bases={'native':n['baseUrl'],'reference':r['baseUrl']};headers={'native':{'Authorization':'Bearer '+a['admin'],'Content-Type':'application/xml'},'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':'application/xml'}}
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
snapshot=lambda:hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t').encode()).hexdigest()
baseline=snapshot();assert baseline==json.loads((E/'literal-edit-fixture.json').read_text())['originalTableSha256']
prefix='legacy-axis-input-'+n['nativeSha256'][:8];target=E/(prefix+'.json');assert not target.exists();state={'nativeSha256':n['nativeSha256'],'reference':r,'baselineSha256':baseline,'cases':[],'requests':[],'status':'RUNNING'}
def save():target.write_text(json.dumps(state,indent=2)+'\n')
def update(version,crs,pos):
 ns='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs';gml='http://www.opengis.net/gml/3.2' if version=='2.0.0' else 'http://www.opengis.net/gml';property='ValueReference' if version=='2.0.0' else 'Name'
 coordinate='<gml:coordinates>'+pos.replace(' ',',')+'</gml:coordinates>' if version=='1.0.0' else '<gml:pos>'+pos+'</gml:pos>'
 filter='<fes:Filter><fes:ResourceId rid="literal_assets.a,b.7"/></fes:Filter>' if version=='2.0.0' else '<ogc:Filter><ogc:FeatureId fid="literal_assets.a%2Cb.7"/></ogc:Filter>'
 return f'<wfs:Transaction xmlns:wfs="{ns}" xmlns:gml="{gml}" xmlns:q="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="{version}"><wfs:Update typeName="q:literal_assets"><wfs:Property><wfs:{property}>geom</wfs:{property}><wfs:Value><gml:Point srsName={quoteattr(crs)}>{coordinate}</gml:Point></wfs:Value></wfs:Property>{filter}</wfs:Update></wfs:Transaction>'
def call(product,body):
 try:
  with urllib.request.urlopen(urllib.request.Request(bases[product]+'/ows',data=body.encode(),headers=headers[product]),timeout=30) as response:status,raw=response.status,response.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 file=prefix+'-'+str(len(state['requests']))+'.xml';assert not(E/file).exists();(E/file).write_bytes(raw);state['requests'].append({'product':product,'requestXml':body,'status':status,'body':file,'sha256':hashlib.sha256(raw).hexdigest()});save()
 accepted=not any(e.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for e in ET.fromstring(raw).iter());return status,accepted
try:
 for version in ['1.0.0','1.1.0','2.0.0']:
  for crs,pos in [('EPSG:4326','127 37'),('urn:ogc:def:crs:EPSG::4326','37 127'),('urn:x-ogc:def:crs:EPSG:4326','37 127'),('http://www.opengis.net/def/crs/EPSG/0/4326','37 127'),('http://www.opengis.net/gml/srs/epsg.xml#4326','37 127'),('http://www.opengis.net/gml/srs/epsg.xml#4326','127 37'),('CRS:84','127 37')]:
   case={'version':version,'srsName':crs,'wirePosition':pos}
   for product in bases:
    try:
     status,accepted=call(product,update(version,crs,pos));case[product]={'status':status,'accepted':accepted,'storedPoint':sql("SELECT ST_AsText(geom) FROM composite.literal_assets WHERE tenant='a,b' AND part=7")}
    finally:
     status,accepted=call(product,update('2.0.0','EPSG:4326','127 37'));assert status==200 and accepted;assert snapshot()==baseline
   state['cases'].append(case);save()
 state.update(status='OBSERVED',finalSha256=snapshot());save()
 for case in state['cases']:print(json.dumps(case))
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex),finalSha256=snapshot());save();raise
