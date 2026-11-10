"""Close historical lexical-wire limitation without re-running valid reference GETs."""
from pathlib import Path
import base64,hashlib,json,os,subprocess,urllib.request,urllib.error,urllib.parse
from xml.sax.saxutils import quoteattr
E=Path(__file__).resolve().parent;n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text());d=json.loads((E/'private/environment.json').read_text())
bases={'native':n['baseUrl'],'reference':r['baseUrl']};assert all(b.startswith('http://127.0.0.1:') for b in bases.values())
headers={'native':{'Authorization':'Bearer '+a['admin'],'Content-Type':'application/xml'},'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':'application/xml'}}
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
snapshot=lambda:hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t').encode()).hexdigest();baseline=snapshot();assert baseline==json.loads((E/'literal-edit-fixture.json').read_text())['originalTableSha256']
prior=json.loads((E/'literal-reference.json').read_text());assert prior['status']=='PASS' and prior['live']['runtimeRevision']=='fbf8bbc9'
prefix='literal-canonical-wire-'+n['nativeSha256'][:8];target=E/(prefix+'.json');assert not target.exists();state={'nativeSha256':n['nativeSha256'],'reference':r,'referenceGetRecordSha256':hashlib.sha256((E/'literal-reference.json').read_bytes()).hexdigest(),'baselineSha256':baseline,'requests':[],'cases':[],'status':'RUNNING'}
def save():target.write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def call(product,path,body=None):
 try:
  with urllib.request.urlopen(urllib.request.Request(bases[product]+path,data=body.encode() if body else None,headers=headers[product]),timeout=30) as response:status,raw=response.status,response.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 f=prefix+'-'+str(len(state['requests']))+'.bin';assert not(E/f).exists();(E/f).write_bytes(raw);state['requests'].append({'product':product,'path':path,'requestXml':body,'requestSha256':hashlib.sha256(body.encode()).hexdigest() if body else None,'status':status,'body':f,'sha256':hashlib.sha256(raw).hexdigest()});save();return status,raw
normalize=lambda raw:sorted((f['id'],f['properties'],f['geometry']) for f in json.loads(raw)['features'])
try:
 for q in prior['requests']:
  if q['method']!='GET' or 'FILTER=' not in q['path']:continue
  raw=(E/q['body']).read_bytes();assert hashlib.sha256(raw).hexdigest()==q['sha256'];status,body=call('native',q['path']);state['cases'].append({'transport':'exact-reference-get','path':q['path'],'equal':status==q['status'] and normalize(body)==normalize(raw),'referenceBody':q['body'],'referenceSha256':q['sha256']});save()
 assert len(state['cases'])==39
 for c in prior['cases']:
  version,component,transport=c['key']
  if transport!='xml':continue
  modern=version=='2.0.0';ns='http://www.opengis.net/fes/2.0' if modern else 'http://www.opengis.net/ogc';p='fes' if modern else 'ogc';wfs='http://www.opengis.net/wfs/2.0' if modern else 'http://www.opengis.net/wfs';fid=c['id']
  selection=f'<{p}:Filter xmlns:{p}="{ns}"><{p}:{"ResourceId rid" if modern else "FeatureId fid"}={quoteattr(fid if modern else urllib.parse.quote(fid,safe="._-"))}/></{p}:Filter>'
  query=f'<wfs:GetFeature xmlns:wfs="{wfs}" xmlns:qa="urn:qa" service="WFS" version="{version}" outputFormat="application/json"><wfs:Query {"typeNames" if modern else "typeName"}="qa:literal_assets">{selection}</wfs:Query></wfs:GetFeature>'
  rows={};statuses={}
  for product in bases:
   status,raw=call(product,'/ows',query);statuses[product]=status;rows[product]=normalize(raw)
  state['cases'].append({'transport':'identical-xml-post','version':version,'component':component,'requestSha256':hashlib.sha256(query.encode()).hexdigest(),'equal':statuses=={'native':200,'reference':200} and rows['native']==rows['reference'] and len(rows['native'])==1 and rows['native'][0][0]==fid});save()
 assert len(state['cases'])==78;state.update(status='PASS' if all(c['equal'] for c in state['cases']) else 'DIFFERENCES_REQUIRING_REVIEW',differences=sum(not c['equal'] for c in state['cases']),finalSha256=snapshot());assert state['finalSha256']==baseline;save();print(json.dumps({'status':state['status'],'conditions':len(state['cases']),'differences':state['differences'],'requests':len(state['requests']),'referenceGetsReused':39}))
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex),finalSha256=snapshot());save();raise
