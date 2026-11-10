"""Qualify no-match IDs and valid-ID controls using one disposable owned row."""
from pathlib import Path
import base64,hashlib,json,os,re,subprocess,urllib.request,urllib.error
import xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text());d=json.loads((E/'private/environment.json').read_text())
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
artifact=json.loads((E/'artifact.json').read_text());assert artifact['sha256']==n['nativeSha256'] and sha(Path(artifact['path']))==n['nativeSha256']
for name,h in artifact['source'].items():assert sha(Path(name))==h,name
baseline_path=E/'qualified-fid-write-baseline-628931a0.json';baseline=json.loads(baseline_path.read_text());assert baseline['status']=='OBSERVED' and baseline['originalDataPreserved']
reference=[x for x in baseline['requests'] if x['product']=='reference'];assert len(reference)==6
for x in reference:assert sha(E/x['body'])==x['sha256']
tenant=baseline['freshTenant'];assert re.fullmatch('qualified_[0-9a-f]{32}',tenant)
predicate="tenant='"+tenant+"' AND part=7107"
prefix='literal-fid-writes-'+n['nativeSha256'][:8];out=E/(prefix+'.json');assert not out.exists()
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
snapshot=lambda exclude:hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.assets t'+(' WHERE NOT ('+predicate+')' if exclude else '')).encode()).hexdigest()
before=snapshot(False);assert before==baseline['beforeSha256']==baseline['finalSha256'];assert sql('SELECT count(*) FROM composite.assets WHERE '+predicate)=='0'
state={'status':'RUNNING','nativeSha256':n['nativeSha256'],'baseline':baseline_path.name,'baselineSha256':sha(baseline_path),'freshTenant':tenant,'beforeSha256':before,'requests':[],'cases':[],'qualifiedReferenceRequestsReused':6,'newReferenceRequests':0}
bases={'native':n['baseUrl'],'reference':r['baseUrl']};assert all(b.startswith('http://127.0.0.1:') for b in bases.values())
assert n['baseUrl']==f'http://127.0.0.1:{a["port"]}'
headers={'native':{'Authorization':'Bearer '+a['admin'],'Content-Type':'application/xml'},'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':'application/xml'}}
def save():out.write_text(json.dumps(state,indent=2)+'\n')
def reset():
 sql('DELETE FROM composite.assets WHERE '+predicate)
 sql("INSERT INTO composite.assets(tenant,part,label,geom) VALUES ('"+tenant+"',7107,'qualified-before',ST_SetSRID(ST_MakePoint(127,37),4326))")
 assert snapshot(True)==before
local=lambda x:x.split('}')[-1]
def result(raw,labels):
 root=ET.fromstring(raw)
 return {'accepted':not any(local(e.tag) in ['Exception','ServiceException','FAILED'] for e in root.iter()),'counters':{local(e.tag):e.text for e in root.iter() if local(e.tag) in ['totalUpdated','totalDeleted','totalInserted']},'labelsAfter':labels}
def call(product,body,version,operation,qualified):
 reset()
 try:
  with urllib.request.urlopen(urllib.request.Request(bases[product]+'/ows',data=body.encode(),headers=headers[product]),timeout=40) as response:status,raw=response.status,response.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 f=prefix+'-'+str(len(state['requests']))+'.xml';assert not(E/f).exists();(E/f).write_bytes(raw)
 labels=json.loads(sql('SELECT COALESCE(json_agg(label),\'[]\')::text FROM composite.assets WHERE '+predicate))
 observed={'status':status,**result(raw,labels)}
 state['requests'].append({'version':version,'operation':operation,'qualified':qualified,'product':product,'requestXml':body,'body':f,'sha256':hashlib.sha256(raw).hexdigest(),**observed});save();assert snapshot(True)==before
 return observed
try:
 for version in ['1.0.0','1.1.0','2.0.0']:
  ns='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs';fns='http://www.opengis.net/fes/2.0' if version=='2.0.0' else 'http://www.opengis.net/ogc'
  for operation in ['Update','Delete']:
   prop='ValueReference' if version=='2.0.0' else 'Name';fields=f'<wfs:Property><wfs:{prop}>label</wfs:{prop}><wfs:Value>qualified-after</wfs:Value></wfs:Property>' if operation=='Update' else ''
   for qualified in [True,False]:
    id=('qa:' if qualified else '')+f'assets.{tenant}.7107'
    selector=f'<f:ResourceId rid="{id}"/>' if version=='2.0.0' else f'<f:FeatureId fid="{id}"/>'
    body=f'<wfs:Transaction xmlns:wfs="{ns}" xmlns:f="{fns}" xmlns:q="urn:qa" service="WFS" version="{version}"><wfs:{operation} typeName="q:assets">{fields}<f:Filter>{selector}</f:Filter></wfs:{operation}></wfs:Transaction>'
    if qualified:
     expected=next(x for x in reference if x['version']==version and x['operation']==operation);assert body==expected['requestXml']
     expected_result={'status':expected['status'],**result((E/expected['body']).read_bytes(),expected['labelsAfter'])}
    else:
     expected_result=call('reference',body,version,operation,qualified);state['newReferenceRequests']+=1
     assert expected_result['status']==200 and expected_result['accepted'] and expected_result['labelsAfter']==(['qualified-after'] if operation=='Update' else [])
    actual=call('native',body,version,operation,qualified);assert actual==expected_result,(version,operation,qualified,actual,expected_result)
    state['cases'].append({'version':version,'operation':operation,'qualified':qualified,'matches':True});save()
 state['status']='PASS'
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));raise
finally:
 sql('DELETE FROM composite.assets WHERE '+predicate);state['finalSha256']=snapshot(False);assert state['finalSha256']==before;state['originalDataPreserved']=True;save()
print(json.dumps({'status':state['status'],'matchingWriteConditions':len(state['cases']),'qualifiedReferenceRequestsReused':6,'newReferenceRequests':state['newReferenceRequests'],'originalDataPreserved':True}))
