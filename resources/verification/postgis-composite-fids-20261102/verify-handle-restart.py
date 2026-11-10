"""Two-stage owned-process restart proof; retain the same request and result key."""
from pathlib import Path
import hashlib,json,os,subprocess,sys,urllib.request,urllib.error,uuid
import xml.etree.ElementTree as ET
from xml.sax.saxutils import quoteattr
E=Path(__file__).resolve().parent;n=json.loads((E/'native-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text());d=json.loads((E/'private/environment.json').read_text())
assert n['baseUrl'].startswith('http://127.0.0.1:') and sys.argv[1] in ['prepare','verify']
prefix='handle-restart-'+n['nativeSha256'][:8];input_path=E/(prefix+'-input.json');output=E/(prefix+'.json')
digest=lambda s:hashlib.sha256(s.encode()).hexdigest()
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
snapshot=lambda:digest(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t'))
original=json.loads((E/'literal-edit-fixture.json').read_text())['originalTableSha256']
opening='<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:q="urn:qa" xmlns:f="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0">'
if sys.argv[1]=='prepare':
 assert not input_path.exists() and not output.exists() and snapshot()==original
 key=str(uuid.uuid4());label='handle-restart-'+uuid.uuid4().hex;handle='재시작 & "safe"'
 xml=opening+f'<wfs:Insert handle={quoteattr(handle)}><q:literal_assets><q:label>{label}</q:label><q:geom><gml:Point srsName="EPSG:4326"><gml:pos>127 37</gml:pos></gml:Point></q:geom></q:literal_assets></wfs:Insert></wfs:Transaction>'
 request={'key':key,'label':label,'handle':handle,'xml':xml,'owner':digest('restart-owner-'+key),'digest':digest('restart-content-'+key),'beforePid':n['pid'],'nativeSha256':n['nativeSha256']}
 input_path.write_text(json.dumps(request,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
 state={'status':'PREPARING','requests':[],'input':input_path.name,'inputSha256':hashlib.sha256(input_path.read_bytes()).hexdigest()}
else:
 request=json.loads(input_path.read_text(encoding='utf-8'));state=json.loads(output.read_text())
 assert state['status']=='PREPARED' and request['beforePid']!=n['pid'] and request['nativeSha256']==n['nativeSha256']
 assert hashlib.sha256(input_path.read_bytes()).hexdigest()==state['inputSha256']
key=request['key'];label=request['label']
assert len(key)==36 and label.startswith('handle-restart-') and label.removeprefix('handle-restart-').isalnum()
old_receipts=lambda:digest(sql("SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY key),'[]')::text FROM tastegeo_edit.operations t WHERE key <> '"+key+"'"))
rows=lambda:int(sql("SELECT count(*) FROM composite.literal_assets WHERE label='"+label+"'"))
def call(mode=None,cleanup=False):
 h={'Authorization':'Bearer '+a['admin'],'Content-Type':'application/xml'}
 if cleanup:
  path='/ows';xml=opening+f'<wfs:Delete typeName="q:literal_assets"><f:Filter><f:PropertyIsEqualTo><f:ValueReference>label</f:ValueReference><f:Literal>{label}</f:Literal></f:PropertyIsEqualTo></f:Filter></wfs:Delete></wfs:Transaction>'
 else:
  path='/rest/feature-edit-operations/'+key;xml=request['xml']
  h.update({'x-tastegeo-edit-owner':request['owner'],'x-tastegeo-edit-digest':request['digest'],'x-tastegeo-edit-mode':mode,'x-tastegeo-edit-generation':d['generation']})
 try:
  with urllib.request.urlopen(urllib.request.Request(n['baseUrl']+path,data=xml.encode(),headers=h),timeout=40) as r:status,raw=r.status,r.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 f=prefix+'-'+str(len(state['requests']))+'.xml';assert not(E/f).exists();(E/f).write_bytes(raw)
 state['requests'].append({'mode':mode,'cleanup':cleanup,'status':status,'body':f,'sha256':hashlib.sha256(raw).hexdigest()});output.write_text(json.dumps(state,indent=2)+'\n');return status,raw
if sys.argv[1]=='prepare':
 state['oldReceiptsSha256']=old_receipts();assert rows()==0
 status,raw=call('execute');assert status==200 and rows()==1
 root=ET.fromstring(raw);assert [e.attrib['handle'] for e in root.iter() if e.tag.endswith('}Feature') and 'handle' in e.attrib]==[request['handle']]
 state.update(status='PREPARED',resultSha256=digest(sql("SELECT result FROM tastegeo_edit.operations WHERE key='"+key+"'")),responseSha256=hashlib.sha256(raw).hexdigest())
else:
 try:
  assert rows()==1
  for mode in ['lookup','execute']:
   status,raw=call(mode);assert status==200 and hashlib.sha256(raw).hexdigest()==state['responseSha256'] and rows()==1
  status,raw=call(cleanup=True);assert status==200 and snapshot()==original
  status,raw=call('execute');assert status==200 and hashlib.sha256(raw).hexdigest()==state['responseSha256'] and rows()==0
  assert digest(sql("SELECT result FROM tastegeo_edit.operations WHERE key='"+key+"'"))==state['resultSha256']
  assert old_receipts()==state['oldReceiptsSha256']
  state.update(status='PASS',afterPid=n['pid'],finalTableSha256=snapshot(),oldReceiptsPreserved=True,originalKeyRetained=True)
 finally:
  if rows():
   status,raw=call(cleanup=True);assert status==200 and snapshot()==original
output.write_text(json.dumps(state,indent=2)+'\n')
print(json.dumps({'status':state['status'],'input':input_path.name,'beforePid':request['beforePid'],'afterPid':n['pid'],'originalKeyRetained':True}))
