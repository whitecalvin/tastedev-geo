"""Current Native versus pinned GeoServer: literal IDs, all WFS versions, DB rollback."""
from pathlib import Path
import argparse,base64,hashlib,json,os,subprocess,urllib.request,urllib.error,urllib.parse
import xml.etree.ElementTree as ET
from xml.sax.saxutils import quoteattr

R=Path.cwd();E=Path(__file__).resolve().parent
parser=argparse.ArgumentParser()
parser.add_argument('--version',choices=['1.0.0','1.1.0','2.0.0'])
args=parser.parse_args()
d=json.loads((E/'private/environment.json').read_text())
native=json.loads((E/'native-live.json').read_text());reference=json.loads((E/'reference-live.json').read_text())
auth=json.loads((E/'private/native/auth.json').read_text())
reader=json.loads((E/'private/reference-auth.json').read_text())
bases={'native':native['baseUrl'],'reference':reference['baseUrl']}
assert all(v.startswith('http://127.0.0.1:') for v in bases.values())
credentials={'native':{'admin':'Bearer '+auth['admin'],'reader':'Bearer '+auth['reader']},'reference':{'admin':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'reader':'Basic '+base64.b64encode((reader['readerUsername']+':'+reader['readerPassword']).encode()).decode()}}
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=[str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
assert sql('SELECT count(*) FROM composite.literal_assets')=='13'
if sql("SELECT count(*) FROM pg_constraint WHERE conrelid='composite.literal_assets'::regclass AND conname='literal_reject_at_db'")=='0':
    sql("ALTER TABLE composite.literal_assets ADD CONSTRAINT literal_reject_at_db CHECK(label <> 'reject-at-db')")
prefix='literal-common-write-'+native['nativeSha256'][:8]+('-'+args.version if args.version else '')
baseline=hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t').encode()).hexdigest()
target=E/(prefix+'.json');assert not target.exists(),'Preserve partial results and resume failed gate explicitly'
state={'nativeSha256':native['nativeSha256'],'reference':reference,'cases':[],'requests':[],'status':'RUNNING','baselineSha256':baseline}
def save():target.write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def call(product,path,body=None,role='admin',method=None):
    content=json.dumps(body).encode() if isinstance(body,dict) else body.encode() if isinstance(body,str) else None
    request=urllib.request.Request(bases[product]+path,data=content,method=method,headers={'Authorization':credentials[product][role],'Content-Type':'application/json' if isinstance(body,dict) else 'application/xml'})
    try:
        with urllib.request.urlopen(request,timeout=30) as r:status,raw=r.status,r.read()
    except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
    assert all(v.encode() not in raw for roles in credentials.values() for v in roles.values())
    name=f'{prefix}-{len(state["requests"]):03d}.bin';assert not(E/name).exists();(E/name).write_bytes(raw)
    state['requests'].append({'product':product,'role':role,'path':path,'requestBody':body,'status':status,'body':name,'sha256':hashlib.sha256(raw).hexdigest()});save();return status,raw
def failed(raw):return any(e.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for e in ET.fromstring(raw).iter())
def transaction(version,content):
    ns='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs'
    return f'<wfs:Transaction xmlns:wfs="{ns}" xmlns:q="urn:qa" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}">{content}</wfs:Transaction>'
def selection(version,fid):
    if version=='2.0.0':return f'<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:ResourceId rid={quoteattr(fid)}/></fes:Filter>'
    return f'<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc"><ogc:FeatureId fid={quoteattr(urllib.parse.quote(fid,safe="._-"))}/></ogc:Filter>'
def success(product,version,content):
    status,raw=call(product,'/ows',transaction(version,content))
    assert status==200 and not failed(raw),(product,version,status,'see saved XML')
    return ET.fromstring(raw)
def read(product,version,fid):
    params={'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,'TYPENAMES' if version=='2.0.0' else 'TYPENAME':'qa:literal_assets','OUTPUTFORMAT':'application/json','FILTER':selection(version,fid)}
    status,raw=call(product,'/ows?'+urllib.parse.urlencode(params));assert status==200
    return json.loads(raw)['features']
def insert(label):return f'<wfs:Insert><q:literal_assets><q:label>{label}</q:label></q:literal_assets></wfs:Insert>'
try:
    # Confirm the owned table publication; never replace an existing resource.
    path='/rest/workspaces/qa/datastores/composite_visibility_20261103/featuretypes'
    status,raw=call('reference',path+'/literal_assets.json')
    if status==404:
        status,_=call('reference',path+'.json',{'featureType':{'name':'literal_assets','nativeName':'literal_assets','srs':'EPSG:4326'}},method='POST');assert status==201
    else:assert status==200 and json.loads(raw)['featureType']['nativeName']=='literal_assets'
    for product in ['native','reference']:
        for version in ([args.version] if args.version else ['1.0.0','1.1.0','2.0.0']):
            assert sql('SELECT count(*) FROM composite.literal_assets')=='13'
            root=success(product,version,insert('legacy-created'))
            ids=[e.attrib.get('fid') or e.attrib.get('rid') for e in root.iter() if e.tag.split('}')[-1] in ['FeatureId','ResourceId']]
            assert len(ids)==1 and ids[0].startswith('literal_assets.fid-'),(product,version,ids)
            fid=ids[0];rows=read(product,version,fid);assert len(rows)==1 and rows[0]['id']==fid and rows[0]['properties']=={'label':'legacy-created'}
            prop='ValueReference' if version=='2.0.0' else 'Name'
            success(product,version,f'<wfs:Update typeName="q:literal_assets"><wfs:Property><wfs:{prop}>label</wfs:{prop}><wfs:Value>legacy-updated</wfs:Value></wfs:Property>{selection(version,fid)}</wfs:Update>')
            assert read(product,version,fid)[0]['properties']['label']=='legacy-updated'
            success(product,version,f'<wfs:Delete typeName="q:literal_assets">{selection(version,fid)}</wfs:Delete>')
            assert read(product,version,fid)==[] and sql('SELECT count(*) FROM composite.literal_assets')=='13'
            literal='literal_assets.a,b.7'
            success(product,version,f'<wfs:Update typeName="q:literal_assets"><wfs:Property><wfs:{prop}>label</wfs:{prop}><wfs:Value>literal-updated</wfs:Value></wfs:Property>{selection(version,literal)}</wfs:Update>')
            assert read(product,version,literal)[0]['properties']['label']=='literal-updated'
            success(product,version,f'<wfs:Update typeName="q:literal_assets"><wfs:Property><wfs:{prop}>label</wfs:{prop}><wfs:Value>original</wfs:Value></wfs:Property>{selection(version,literal)}</wfs:Update>')
            status,raw=call(product,'/ows',transaction(version,f'<wfs:Update typeName="q:literal_assets"><wfs:Property><wfs:{prop}>label</wfs:{prop}><wfs:Value>rollback-first</wfs:Value></wfs:Property>{selection(version,literal)}</wfs:Update>'+insert('reject-at-db')))
            assert failed(raw),(product,version,'DB failure not surfaced')
            assert sql('SELECT count(*) FROM composite.literal_assets')=='13','DB CHECK failure left a partial insert'
            assert read(product,version,literal)[0]['properties']['label']=='original','Earlier UPDATE was not rolled back'
            status,raw=call(product,'/ows',transaction(version,f'<wfs:Update typeName="q:literal_assets"><wfs:Property><wfs:{prop}>label</wfs:{prop}><wfs:Value>must-not-write</wfs:Value></wfs:Property>{selection(version,literal)}</wfs:Update>'),role='reader')
            assert status in (401,403) or failed(raw)
            assert sql('SELECT count(*) FROM composite.literal_assets')=='13'
            state['cases'].append({'product':product,'version':version,'literalDefaultIdRoundTrip':True,'crud':True,'databaseSecondOperationRollback':True,'literalCommaUpdate':True,'readerWriteDenied':True,'finalRows':13,'generatedRowsRemaining':0});save()
    assert sql("SELECT count(*) FROM composite.literal_assets WHERE label<>'original'")=='0'
    state['finalSha256']=hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t').encode()).hexdigest()
    assert state['finalSha256']==baseline
    state['status']='PASS';save();print('Literal CRUD, DB rollback and write denial passed: '+str(len(state['cases']))+' product/version profiles')
except Exception as ex:
    state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));save();raise
