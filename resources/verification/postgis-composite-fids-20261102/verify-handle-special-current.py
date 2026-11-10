"""Owned WFS transaction-handle contract; remove only fresh marked insertions."""
from pathlib import Path
import base64,hashlib,json,os,subprocess,urllib.request,urllib.error,uuid
from xml.sax.saxutils import quoteattr,escape
import xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text());d=json.loads((E/'private/environment.json').read_text())
bases={'native':n['baseUrl']};assert all(b.startswith('http://127.0.0.1:') for b in bases.values())
headers={'native':{'Authorization':'Bearer '+a['admin'],'Content-Type':'application/xml'},'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':'application/xml'}}
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
snapshot=lambda:hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t').encode()).hexdigest();baseline=snapshot();assert baseline==json.loads((E/'literal-edit-fixture.json').read_text())['originalTableSha256']
prefix='transaction-handle-special-qualified-'+n['nativeSha256'][:8];target=E/(prefix+'.json');assert not target.exists();state={'nativeSha256':n['nativeSha256'],'reference':r,'baselineSha256':baseline,'requests':[],'cases':[],'status':'RUNNING'}
def save():target.write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def call(product,body):
 try:
  with urllib.request.urlopen(urllib.request.Request(bases[product]+'/ows',data=body.encode(),headers=headers[product]),timeout=40) as response:status,raw=response.status,response.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 f=prefix+'-'+str(len(state['requests']))+'.xml';assert not(E/f).exists();(E/f).write_bytes(raw);state['requests'].append({'product':product,'requestXml':body,'status':status,'body':f,'sha256':hashlib.sha256(raw).hexdigest()});save();return status,raw
local=lambda tag:tag.split('}')[-1]
artifact=json.loads((E/'artifact.json').read_text())
assert artifact['sha256']==n['nativeSha256']
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
for name,digest in artifact['source'].items():assert sha(Path(name))==digest,name
assert sha(Path(artifact['path']))==artifact['sha256']
reference_path=E/'transaction-handle-special-reference-20261106.json'
reference=json.loads(reference_path.read_text())
assert reference['status']=='OBSERVED' and reference['finalSha256']==baseline
for request in reference['requests']:
 if request['product']=='reference':assert sha(E/request['body'])==request['sha256']
state['reusedReference']={'record':reference_path.name,'sha256':sha(reference_path),'liveReferenceRequests':0,'comparison':'identical XML handle structure, status, success/failure, ID count and marked row count; generated IDs differ'}

try:
 for version in ['1.1.0','2.0.0']:
  ns='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs';gml='http://www.opengis.net/gml/3.2' if version=='2.0.0' else 'http://www.opengis.net/gml';filter_ns='http://www.opengis.net/fes/2.0' if version=='2.0.0' else 'http://www.opengis.net/ogc';property='ValueReference' if version=='2.0.0' else 'PropertyName'
  opening=f'<wfs:Transaction xmlns:wfs="{ns}" xmlns:gml="{gml}" xmlns:q="urn:qa" xmlns:f="{filter_ns}" service="WFS" version="{version}" handle={quoteattr('whole & chr-safe')}>'.replace('chr-safe','&quot;quoted&quot;&#9;line')
  def insert(label,handle):
   coordinate='<gml:coordinates>127,37</gml:coordinates>' if version=='1.0.0' else '<gml:pos>127 37</gml:pos>'
   return f'<wfs:Insert handle={quoteattr(handle)}><q:literal_assets><q:label>{escape(label)}</q:label><q:geom><gml:Point srsName="EPSG:4326">{coordinate}</gml:Point></q:geom></q:literal_assets></wfs:Insert>'
  for failure in [False,True]:
   case={'version':version,'databaseFailure':failure}
   for product in bases:
    marker='handles-'+uuid.uuid4().hex;labels=[marker+'-first',marker+'-second'];assert sql("SELECT count(*) FROM composite.literal_assets WHERE label LIKE '"+marker+"%'")=='0'
    request=opening+insert(labels[0],'first & '+chr(34)+'quoted'+chr(34)+chr(9)+'line')+insert('reject-at-db' if failure else labels[1],'second & '+chr(34)+'quoted'+chr(34))+'</wfs:Transaction>'
    try:
     status,raw=call(product,request);root=ET.fromstring(raw);accepted=not any(local(e.tag) in ['Exception','ServiceException','FAILED'] for e in root.iter())
     handle_nodes=[{'element':local(e.tag),'attributes':dict(e.attrib)} for e in root.iter() if any(local(k) in ['handle','locator'] for k in e.attrib)]
     fid_values=[v for e in root.iter() for k,v in e.attrib.items() if local(e.tag) in ['ResourceId','FeatureId'] and local(k) in ['rid','fid']]
     case[product]={'status':status,'accepted':accepted,'handles':handle_nodes,'returnedIdCount':len(fid_values),'markedRows':int(sql("SELECT count(*) FROM composite.literal_assets WHERE label LIKE '"+marker+"%'"))}
    finally:
     predicates=''.join(f'<f:PropertyIsEqualTo><f:{property}>label</f:{property}><f:Literal>{label}</f:Literal></f:PropertyIsEqualTo>' for label in labels)
     cleanup=opening+f'<wfs:Delete typeName="q:literal_assets"><f:Filter><f:Or>{predicates}</f:Or></f:Filter></wfs:Delete></wfs:Transaction>'
     st,raw=call(product,cleanup);assert st==200 and not any(local(e.tag) in ['Exception','ServiceException','FAILED'] for e in ET.fromstring(raw).iter());assert snapshot()==baseline
   case['reference']=next(c['reference'] for c in reference['cases'] if c['version']==version and c['databaseFailure']==failure)
   # Exception locators are compared by presence in this correlation contract;
   # SQL diagnostic text is covered separately and is not a handle.
   def normalized(result):
    return {k:v for k,v in result.items() if k!='handles'}|{'handles':[h for h in result['handles'] if 'handle' in h['attributes']]}
   assert normalized(case['native'])==normalized(case['reference']),case
   state['cases'].append(case);save()
 state.update(status='PASS',finalSha256=snapshot(),conditions=len(state['cases']));save();print(json.dumps({'status':state['status'],'cases':state['cases']},ensure_ascii=False))
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex),finalSha256=snapshot());save();raise
