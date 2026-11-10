"""Exercise the owned WFS2 result broker without changing old keys or rows."""
from pathlib import Path
import hashlib,json,os,subprocess,urllib.request,urllib.error,uuid
import xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent
n=json.loads((E/'native-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text());d=json.loads((E/'private/environment.json').read_text())
assert n['baseUrl'].startswith('http://127.0.0.1:')
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
digest=lambda s:hashlib.sha256(s.encode()).hexdigest()
snapshot=lambda:digest(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t'))
baseline=snapshot();assert baseline==json.loads((E/'literal-edit-fixture.json').read_text())['originalTableSha256']
key=str(uuid.uuid4());owner=digest('owned-handle-receipt-'+key);request_digest=digest('handle-payload-'+key);label='receipt-handle-'+uuid.uuid4().hex
old_receipts=lambda:digest(sql("SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY key),'[]')::text FROM tastegeo_edit.operations t WHERE key <> '"+key+"'"))
old=old_receipts();prefix='handle-receipt-'+n['nativeSha256'][:8];out=E/(prefix+'.json');assert not out.exists()
state={'status':'RUNNING','nativeSha256':n['nativeSha256'],'key':key,'baselineSha256':baseline,'oldReceiptsSha256':old,'requests':[]};out.write_text(json.dumps(state,indent=2)+'\n')
opening='<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:q="urn:qa" xmlns:f="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0" handle="root &amp; safe">'
body=opening+f'<wfs:Insert handle="operation &amp; &quot;safe&quot;"><q:literal_assets><q:label>{label}</q:label><q:geom><gml:Point srsName="EPSG:4326"><gml:pos>127 37</gml:pos></gml:Point></q:geom></q:literal_assets></wfs:Insert></wfs:Transaction>'
def call(path,xml,mode=None,other_owner=False,reader=False):
 h={'Authorization':'Bearer '+a['reader' if reader else 'admin'],'Content-Type':'application/xml'}
 if mode:h.update({'x-tastegeo-edit-owner':digest('different-owner') if other_owner else owner,'x-tastegeo-edit-digest':request_digest,'x-tastegeo-edit-mode':mode,'x-tastegeo-edit-generation':d['generation']})
 try:
  with urllib.request.urlopen(urllib.request.Request(n['baseUrl']+path,data=xml.encode(),headers=h),timeout=40) as r:status,raw=r.status,r.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 f=prefix+'-'+str(len(state['requests']))+'.xml';assert not(E/f).exists();(E/f).write_bytes(raw)
 state['requests'].append({'path':path,'mode':mode,'differentOwner':other_owner,'readerAccount':reader,'status':status,'body':f,'sha256':hashlib.sha256(raw).hexdigest()})
 out.write_text(json.dumps(state,indent=2)+'\n');return status,raw
local=lambda x:x.split('}')[-1]
def rows():return int(sql("SELECT count(*) FROM composite.literal_assets WHERE label='"+label+"'"))
path='/rest/feature-edit-operations/'+key
cleanup=opening+f'<wfs:Delete typeName="q:literal_assets"><f:Filter><f:PropertyIsEqualTo><f:ValueReference>label</f:ValueReference><f:Literal>{label}</f:Literal></f:PropertyIsEqualTo></f:Filter></wfs:Delete></wfs:Transaction>'
try:
 assert rows()==0
 status,first=call(path,body,'execute');assert status==200,(status,first[:500])
 root=ET.fromstring(first);assert not any(local(e.tag) in ['Exception','ServiceException','FAILED'] for e in root.iter())
 assert [e.attrib['handle'] for e in root.iter() if local(e.tag)=='Feature' and 'handle' in e.attrib]==['operation & "safe"']
 assert rows()==1
 result=json.loads(sql("SELECT result FROM tastegeo_edit.operations WHERE key='"+key+"'"))
 assert result['handles']['insertions']==[{'count':1,'handle':'operation & "safe"'}]
 result_hash=digest(sql("SELECT result FROM tastegeo_edit.operations WHERE key='"+key+"'"))
 for mode in ['execute','lookup']:
  status,raw=call(path,body,mode);assert status==200 and raw==first and rows()==1
 status,raw=call(path,body,'lookup',True);assert status==404 and rows()==1
 status,raw=call(path,body,'lookup',reader=True);assert status==403 and rows()==1
 status,raw=call('/ows',cleanup);assert status==200 and snapshot()==baseline
 # Completed results remain immutable even after the inserted row was removed.
 status,raw=call(path,body,'execute');assert status==200 and raw==first and rows()==0
 assert digest(sql("SELECT result FROM tastegeo_edit.operations WHERE key='"+key+"'"))==result_hash
 assert old_receipts()==old
 state.update(status='PASS',resultSha256=result_hash,finalSha256=snapshot(),oldReceiptsPreserved=True,generatedReceiptPreserved=True)
except Exception as ex:
 state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));raise
finally:
 if rows():
  status,raw=call('/ows',cleanup);assert status==200 and snapshot()==baseline
 state['finalSha256']=snapshot();out.write_text(json.dumps(state,indent=2)+'\n')
print(json.dumps({k:v for k,v in state.items() if k!='requests'}))
