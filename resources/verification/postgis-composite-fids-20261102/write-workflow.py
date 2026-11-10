"""Owned fixture only: real WFS CRUD, denied writes and atomic rollback."""
from pathlib import Path
import base64, hashlib, json, os, subprocess, sys, urllib.error, urllib.parse, urllib.request
import xml.etree.ElementTree as ET

R = Path.cwd()
E = Path(__file__).resolve().parent
d = json.loads((E/'private/environment.json').read_text())
n = json.loads((E/'private/native/auth.json').read_text())
r = json.loads((E/'private/reference-auth.json').read_text())
live = json.loads((E/'native-live.json').read_text())
artifact = json.loads((E/'artifact.json').read_text())
assert live['nativeSha256'] == artifact['sha256']
assert hashlib.sha256((R/artifact['path']).read_bytes()).hexdigest() == artifact['sha256']
bases = {'native': live['baseUrl'], 'reference': json.loads((E/'reference-live.json').read_text())['baseUrl']}
assert all(base.startswith('http://127.0.0.1:') for base in bases.values())
prefix = 'write-workflow-' + artifact['sha256'][:8]
records = []
cases = []
resume_first = False
if (E/(prefix+'.json')).exists():
    assert '--resume' in sys.argv, 'Preserve previous attempts'
    old = json.loads((E/(prefix+'.json')).read_text())
    assert old['status']=='FAILED' and len(old['requests'])==7 and old['baseline']==old['final']
    for record in old['requests']:
        assert hashlib.sha256((E/record['body']).read_bytes()).hexdigest()==record['sha256']
    archived = E/(prefix+'-initial-legacy-status.json')
    assert not archived.exists()
    archived.write_bytes((E/(prefix+'.json')).read_bytes())
    records = old['requests']
    resume_first = True
auth = {
    'native': {'admin': 'Bearer '+n['admin'], 'reader': 'Bearer '+n['reader']},
    'reference': {'admin': 'Basic '+base64.b64encode(b'admin:geoserver').decode(),
                  'reader': 'Basic '+base64.b64encode((r['readerUsername']+':'+r['readerPassword']).encode()).decode()},
}
env = {k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
psql = [str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),
        '-X', '-At', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', str(d['port']),
        '-U', 'life_owner', '-d', 'tastegeo_composite_20261102']

def sql(command):
    return subprocess.check_output(psql+['-c',command],env=env,text=True,encoding='utf-8').strip()

assert Path(sql("SELECT current_setting('data_directory')")).resolve() == (E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment') == d['marker']

def snapshot():
    return {table: hashlib.sha256(sql(f'SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text,\'[]\') FROM composite.{table} t').encode()).hexdigest()
            for table in ['assets','uuid_assets','numeric_assets']}

baseline = snapshot()
if resume_first:
    assert baseline==old['baseline']

def save():
    (E/(prefix+'.json')).write_text(json.dumps({'candidate':artifact['sha256'],'cases':cases,'requests':records,
        'baseline':baseline,'operatingDataTouched':False,'status':'IN_PROGRESS'},indent=2)+'\n',encoding='utf-8',newline='\n')

def call(product, path, body=None, role='admin'):
    req = urllib.request.Request(bases[product]+path,data=body.encode() if body else None,
        headers={'Authorization':auth[product][role], **({'Content-Type':'application/xml'} if body else {})})
    try:
        with urllib.request.urlopen(req,timeout=40) as response: status,data=response.status,response.read()
    except urllib.error.HTTPError as error: status,data=error.code,error.read()
    assert all(secret.encode() not in data for secret in [n['admin'],n['reader'],r['readerPassword']])
    name = f'{prefix}-{len(records):03d}-{product}.bin'
    assert not (E/name).exists()
    (E/name).write_bytes(data)
    records.append({'product':product,'role':role,'path':path,'requestXml':body,'status':status,'body':name,
                    'sha256':hashlib.sha256(data).hexdigest()})
    save()
    return status,data

def xml(version, content):
    ns = 'http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs'
    return f'<wfs:Transaction xmlns:wfs="{ns}" xmlns:f="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="{version}">{content}</wfs:Transaction>'

def insert(table, tenant, part, key='part'):
    return f'<wfs:Insert><f:{table}><f:tenant>{tenant}</f:tenant><f:{key}>{part}</f:{key}><f:label>created</f:label></f:{table}></wfs:Insert>'

def selection(version, fid):
    return f'<fes:Filter><fes:ResourceId rid="{fid}"/></fes:Filter>' if version=='2.0.0' else f'<ogc:Filter><ogc:FeatureId fid="{fid}"/></ogc:Filter>'

def success(product, version, content):
    status, body = call(product,'/ows',xml(version,content))
    root = ET.fromstring(body)
    assert status==200 and not any(node.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for node in root.iter()), (product,version,status,'See preserved response')
    assert root.tag.split('}')[-1] in ['TransactionResponse','WFS_TransactionResponse'], root.tag
    return root

def rows(product, version, table, fid):
    args = {'service':'WFS','version':version,'request':'GetFeature','outputFormat':'application/json',
            'typeNames' if version=='2.0.0' else 'typeName':'qa:'+table,'featureID':fid}
    status,body = call(product,'/ows?'+urllib.parse.urlencode(args),role='reader')
    assert status==200
    return json.loads(body)['features']

try:
    for product in ['native','reference']:
        for version in ['1.0.0','1.1.0','2.0.0']:
            tenant = 'qa_write_'+product+'_'+version.replace('.','_')
            assert sql(f"SELECT count(*) FROM composite.assets WHERE tenant='{tenant}'")=='0'
            fid = f'assets.{tenant}.73'
            reuse = resume_first and product=='native' and version=='1.0.0'
            if not reuse:
                success(product,version,insert('assets',tenant,'73'))
                found = rows(product,version,'assets',fid)
                assert len(found)==1 and found[0]['id']==fid and found[0]['properties']['label']=='created'
                prop = 'ValueReference' if version=='2.0.0' else 'Name'
                success(product,version,f'<wfs:Update typeName="f:assets"><wfs:Property><wfs:{prop}>label</wfs:{prop}><wfs:Value>updated</wfs:Value></wfs:Property>{selection(version,fid)}</wfs:Update>')
                found = rows(product,version,'assets',fid)
                assert len(found)==1 and found[0]['properties']['label']=='updated'
                success(product,version,f'<wfs:Delete typeName="f:assets">{selection(version,fid)}</wfs:Delete>')
                assert rows(product,version,'assets',fid)==[]
                assert snapshot()==baseline
            # A valid first insert followed by a real duplicate-PK failure must
            # roll back both writes; the successful CRUD above proves parsing.
            if reuse:
                status,body = records[6]['status'],(E/records[6]['body']).read_bytes()
            else:
                status,body = call(product,'/ows',xml(version,insert('assets',tenant,'74')+insert('assets','south','7')))
            root = ET.fromstring(body)
            assert any(node.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for node in root.iter()), (product,version,status)
            assert snapshot()==baseline, 'Failed transaction changed fixture data'
            status,body = call(product,'/ows',xml(version,insert('assets',tenant,'75')),role='reader')
            assert status in [401,403] or any(node.tag.split('}')[-1] in ['Exception','ServiceException'] for node in ET.fromstring(body).iter())
            assert snapshot()==baseline
            cases.append({'product':product,'version':version,'table':'assets','crud':True,'duplicateRollback':True,'readerWriteDenied':True,'baselineUnchanged':True,'reusedPriorCrudAndRollback':reuse})
            save()
    report = json.loads((E/(prefix+'.json')).read_text())
    report.update(status='PASS',final=snapshot(),scope='Actual three-version composite CRUD, duplicate-PK rollback and reader denial; browser, receipt and restart checks remain pending')
    (E/(prefix+'.json')).write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8',newline='\n')
    print('Actual WFS workflow passed:',len(cases),'product/version profiles')
except Exception as error:
    report = json.loads((E/(prefix+'.json')).read_text())
    report.update(status='FAILED',failureType=type(error).__name__,failure=str(error),final=snapshot())
    (E/(prefix+'.json')).write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8',newline='\n')
    raise
