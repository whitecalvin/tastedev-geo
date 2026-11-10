"""Single-key/INCLUDE regression through the current public WFS endpoints."""
from pathlib import Path
import argparse,base64,hashlib,json,os,subprocess,urllib.request,urllib.error,urllib.parse
import xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent
parser=argparse.ArgumentParser()
parser.add_argument('--version',choices=['1.0.0','1.1.0','2.0.0'])
args=parser.parse_args()
d=json.loads((E/'private/environment.json').read_text());n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text());reader=json.loads((E/'private/reference-auth.json').read_text())
bases={'native':n['baseUrl'],'reference':r['baseUrl']}
credentials={'native':{'admin':'Bearer '+a['admin'],'reader':'Bearer '+a['reader']},'reference':{'admin':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'reader':'Basic '+base64.b64encode((reader['readerUsername']+':'+reader['readerPassword']).encode()).decode()}}
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
prefix='single-key-'+n['nativeSha256'][:8]+('-'+args.version if args.version else '');target=E/(prefix+'.json');assert not target.exists()
marker=E/'single-key-preservation-fixture.json'
if not marker.exists():
 assert sql("SELECT to_regclass('composite.single_baseline') IS NULL")=='t'
 sql("""BEGIN; CREATE TABLE composite.single_baseline(id bigint NOT NULL,label text CHECK(label <> 'reject-at-db'),geom geometry(Point,4326),PRIMARY KEY(id) INCLUDE(label,geom));
 INSERT INTO composite.single_baseline VALUES(7,'single-first',ST_Point(127,37,4326)),(8,'single-second',ST_Point(128,38,4326));
 GRANT SELECT,INSERT,UPDATE,DELETE ON composite.single_baseline TO store_app; COMMIT;""")
 marker.write_text(json.dumps({'ownedOnly':True,'key':['id'],'includeColumns':['label','geom'],'rows':2})+'\n')
def digest():return hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY id)::text FROM composite.single_baseline t').encode()).hexdigest()
baseline=digest();assert sql('SELECT count(*) FROM composite.single_baseline')=='2'
state={'nativeSha256':n['nativeSha256'],'reference':r,'baselineSha256':baseline,'requests':[],'cases':[],'status':'RUNNING'}
def save():target.write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def call(product,path,body=None,role='admin',method=None):
 headers={'Content-Type':'application/json' if isinstance(body,dict) else 'application/xml'}
 if role:headers['Authorization']=credentials[product][role]
 data=json.dumps(body).encode() if isinstance(body,dict) else body.encode() if isinstance(body,str) else None
 try:
  with urllib.request.urlopen(urllib.request.Request(bases[product]+path,data=data,headers=headers,method=method),timeout=30) as response:status,raw=response.status,response.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 assert all(value.encode() not in raw for roles in credentials.values() for value in roles.values())
 name=prefix+'-'+str(len(state['requests']))+'.bin';assert not(E/name).exists();(E/name).write_bytes(raw);state['requests'].append({'product':product,'role':role,'path':path,'requestBody':body,'status':status,'body':name,'sha256':hashlib.sha256(raw).hexdigest()});save();return status,raw
def failed(raw):return any(e.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for e in ET.fromstring(raw).iter())
def wrap(version,content):
 ns='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs'
 return f'<wfs:Transaction xmlns:wfs="{ns}" xmlns:f="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="{version}">{content}</wfs:Transaction>'
def selection(version,fid):return f'<fes:Filter><fes:ResourceId rid="{fid}"/></fes:Filter>' if version=='2.0.0' else f'<ogc:Filter><ogc:FeatureId fid="{fid}"/></ogc:Filter>'
def query(product,version,fid=None,role='reader'):
 params={'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,'TYPENAMES' if version=='2.0.0' else 'TYPENAME':'qa:single_baseline','OUTPUTFORMAT':'application/json'}
 if fid:params['FEATUREID']=fid
 status,raw=call(product,'/ows?'+urllib.parse.urlencode(params),role=role)
 if role is None:assert status in (401,403) and b'single-first' not in raw;return None
 assert status==200;return sorted(json.loads(raw)['features'],key=lambda f:f['id'])
def success(product,version,content):
 status,raw=call(product,'/ows',wrap(version,content));assert status==200 and not failed(raw),(product,version,status)
 return ET.fromstring(raw)
try:
 path='/rest/workspaces/qa/datastores/composite_visibility_20261103/featuretypes'
 for product in bases:
  status,raw=call(product,path+'/single_baseline.json')
  if status==404:
   status,_=call(product,path+'.json',{'featureType':{'name':'single_baseline','nativeName':'single_baseline','srs':'EPSG:4326'}},method='POST');assert status==201
  else:assert status==200 and json.loads(raw)['featureType']['nativeName']=='single_baseline'
 for version in ([args.version] if args.version else ['1.0.0','1.1.0','2.0.0']):
  if version=='2.0.0':
   for product in bases:
    status,raw=call(product,'/ows?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0')
    assert status==200
    constraints={e.attrib.get('name'):next((v.text for v in e if v.tag.split('}')[-1]=='DefaultValue'),None) for e in ET.fromstring(raw).iter() if e.tag.split('}')[-1]=='Constraint'}
    assert all(constraints[name]=='FALSE' for name in ['ImplementsFeatureVersioning','ImplementsVersionNav']),constraints
  all_rows={p:query(p,version) for p in bases};selected={p:query(p,version,'single_baseline.7') for p in bases}
  for p in bases:query(p,version,role=None)
  normalize=lambda rows:[{k:f[k] for k in ['id','properties','geometry']} for f in rows]
  assert normalize(all_rows['native'])==normalize(all_rows['reference'])
  assert normalize(selected['native'])==normalize(selected['reference']) and len(selected['native'])==1
  assert [f['id'] for f in all_rows['native']]==['single_baseline.7','single_baseline.8']
  prop='ValueReference' if version=='2.0.0' else 'Name'
  def update(label):return f'<wfs:Update typeName="f:single_baseline"><wfs:Property><wfs:{prop}>label</wfs:{prop}><wfs:Value>{label}</wfs:Value></wfs:Property>{selection(version,"single_baseline.7")}</wfs:Update>'
  def insert(label):return f'<wfs:Insert><f:single_baseline><f:label>{label}</f:label></f:single_baseline></wfs:Insert>'
  for product in bases:
   success(product,version,update('single-updated'));assert query(product,version,'single_baseline.7')[0]['properties']['label']=='single-updated'
   if version=='2.0.0':
    gml='<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:f="urn:qa" service="WFS" version="2.0.0"><wfs:Query typeNames="f:single_baseline">'+selection(version,'single_baseline.7')+'</wfs:Query></wfs:GetFeature>'
    status,raw=call(product,'/ows',gml)
    assert status==200 and b'single-updated' in raw and b'single-first' not in raw
   _,raw=call(product,'/ows',wrap(version,update('must-rollback')+insert('reject-at-db')));assert failed(raw)
   assert query(product,version,'single_baseline.7')[0]['properties']['label']=='single-updated'
   success(product,version,update('single-first'));assert digest()==baseline
   root=success(product,version,insert('single-created'));ids=[e.attrib.get('fid') or e.attrib.get('rid') for e in root.iter() if e.tag.split('}')[-1] in ['FeatureId','ResourceId']];assert ids==['single_baseline.9']
   assert query(product,version,ids[0])[0]['properties']['label']=='single-created'
   success(product,version,f'<wfs:Delete typeName="f:single_baseline">{selection(version,ids[0])}</wfs:Delete>');assert digest()==baseline
   status,raw=call(product,'/ows',wrap(version,update('denied-must-not-write')),role='reader');assert status in (401,403) or failed(raw);assert digest()==baseline
  state['cases'].append({'version':version,'fullAndFidExact':True,'anonymousDeniedBoth':True,'crudAndDbRollbackBoth':True,'readerWritesDeniedBoth':True,'baselineRestored':True});save()
 state.update(status='PASS',finalSha256=digest());save();print('Single-key INCLUDE passed: '+','.join(c['version'] for c in state['cases'])+' full/FID, anonymous denial, CRUD, DB rollback and reader denial')
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex),finalSha256=digest());save();raise
