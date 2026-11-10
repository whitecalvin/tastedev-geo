"""Use one fresh marked row only; never mutate a pre-existing fixture row."""
from pathlib import Path
import base64,hashlib,json,os,subprocess,urllib.request,urllib.error,uuid
import xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text());d=json.loads((E/'private/environment.json').read_text())
prefix='qualified-fid-write-baseline-'+n['nativeSha256'][:8];out=E/(prefix+'.json');assert not out.exists()
artifact=json.loads((E/('artifact-'+n['nativeSha256']+'.json')).read_text());assert hashlib.sha256(Path(artifact['path']).read_bytes()).hexdigest()==n['nativeSha256']
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
tenant='qualified_'+uuid.uuid4().hex;predicate="tenant='"+tenant+"' AND part=7107"
snapshot=lambda exclude:hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.assets t'+(' WHERE NOT ('+predicate+')' if exclude else '')).encode()).hexdigest()
before=snapshot(False);assert before=='74cfb8771f91d1c4fb69035531f39d0230873647d6aa8f3ccba51c85fa14bf00'
assert sql('SELECT count(*) FROM composite.assets WHERE '+predicate)=='0'
state={'status':'RUNNING','nativeSha256':n['nativeSha256'],'reference':r,'freshTenant':tenant,'beforeSha256':before,'requests':[],'scope':'Namespace-qualified FID update/delete on a fresh disposable row; original rows never selected by setup or cleanup'}
bases={'reference':r['baseUrl'],'native':n['baseUrl']};assert all(b.startswith('http://127.0.0.1:') for b in bases.values())
headers={'native':{'Authorization':'Bearer '+a['admin'],'Content-Type':'application/xml'},'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':'application/xml'}}
def save():out.write_text(json.dumps(state,indent=2)+'\n')
def reset():
 sql('DELETE FROM composite.assets WHERE '+predicate)
 sql("INSERT INTO composite.assets(tenant,part,label,geom) VALUES ('"+tenant+"',7107,'qualified-before',ST_SetSRID(ST_MakePoint(127,37),4326))")
 assert snapshot(True)==before
local=lambda x:x.split('}')[-1]
try:
 for version in ['1.0.0','1.1.0','2.0.0']:
  ns='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs';fns='http://www.opengis.net/fes/2.0' if version=='2.0.0' else 'http://www.opengis.net/ogc'
  selector=f'<f:ResourceId rid="qa:assets.{tenant}.7107"/>' if version=='2.0.0' else f'<f:FeatureId fid="qa:assets.{tenant}.7107"/>'
  filter=f'<f:Filter>{selector}</f:Filter>'
  for operation in ['Update','Delete']:
   prop='ValueReference' if version=='2.0.0' else 'Name'
   fields=f'<wfs:Property><wfs:{prop}>label</wfs:{prop}><wfs:Value>qualified-after</wfs:Value></wfs:Property>' if operation=='Update' else ''
   body=f'<wfs:Transaction xmlns:wfs="{ns}" xmlns:f="{fns}" xmlns:q="urn:qa" service="WFS" version="{version}"><wfs:{operation} typeName="q:assets">{fields}{filter}</wfs:{operation}></wfs:Transaction>'
   for product,base in bases.items():
    reset()
    try:
     with urllib.request.urlopen(urllib.request.Request(base+'/ows',data=body.encode(),headers=headers[product]),timeout=40) as response:status,raw=response.status,response.read()
    except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
    f=prefix+'-'+str(len(state['requests']))+'.xml';assert not(E/f).exists();(E/f).write_bytes(raw);root=ET.fromstring(raw)
    labels=json.loads(sql('SELECT COALESCE(json_agg(label),\'[]\')::text FROM composite.assets WHERE '+predicate))
    counters={local(e.tag):e.text for e in root.iter() if local(e.tag) in ['totalUpdated','totalDeleted','totalInserted']}
    state['requests'].append({'version':version,'operation':operation,'product':product,'requestXml':body,'status':status,'body':f,'sha256':hashlib.sha256(raw).hexdigest(),'labelsAfter':labels,'counters':counters});save();assert snapshot(True)==before
 state['status']='OBSERVED'
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));raise
finally:
 sql('DELETE FROM composite.assets WHERE '+predicate);state['finalSha256']=snapshot(False);assert state['finalSha256']==before;state['originalDataPreserved']=True;save()
print(json.dumps({'status':state['status'],'originalDataPreserved':True,'cases':[{'version':x['version'],'operation':x['operation'],'product':x['product'],'labelsAfter':x['labelsAfter'],'counters':x['counters']} for x in state['requests']]}))
