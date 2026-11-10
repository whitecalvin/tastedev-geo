"""Exercise the current immutable Native's complete public ID envelope on owned rows."""
from pathlib import Path
import hashlib, json, os, shutil, subprocess, urllib.error, urllib.parse, urllib.request
import xml.etree.ElementTree as ET
from xml.sax.saxutils import quoteattr

R = Path.cwd()
E = Path(__file__).resolve().parent
sha = lambda path: hashlib.sha256(path.read_bytes()).hexdigest()
artifact = json.loads((E/'artifact.json').read_text())
live = json.loads((E/'native-live.json').read_text())
assert live['nativeSha256'] == artifact['sha256'] == sha(R/artifact['path'])
assert live['baseUrl'].startswith('http://127.0.0.1:')
auth = json.loads((E/'private/native/auth.json').read_text())
database = json.loads((E/'private/environment.json').read_text())
env = {k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
psql = [str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'), '-X', '-At', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', str(database['port']), '-U', 'life_owner', '-d', 'tastegeo_composite_20261102']
def sql(text):
    return subprocess.check_output(psql+['-c',text], env=env, text=True, encoding='utf-8').strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve() == (E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment') == database['marker']
def baseline():
    return {table: hashlib.sha256(sql(f"SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text,'[]') FROM composite.{table} t").encode()).hexdigest()
            for table in ['assets','numeric_assets','uuid_assets']}
before = baseline()
assert before == json.loads((E/'identity-final-data-state.json').read_text())['final'], 'Original fixture rows changed; investigate before any write'
prefix = 'boundary-http-'+artifact['sha256'][:8]
target = E/(prefix+'.json')
previous = json.loads(target.read_text()) if target.exists() else None
if previous:
    assert previous['candidate'] == artifact['sha256'] and previous['baselineBefore'] == before
    assert previous['baselineAfter'] == before
    for record in previous['requests']:
        assert sha(E/record['body']) == record['sha256']
    archive = target.with_name(target.stem+'-before-denial-resume.json')
    assert not archive.exists(), 'Inspect prior checkpoint before another resume'
    shutil.copy2(target, archive)
records = previous['requests'] if previous else []
def call(path, body=None, role='admin'):
    headers = {'Content-Type':'application/xml'} if body else {}
    if role:
        headers['Authorization'] = 'Bearer '+auth[role]
    request = urllib.request.Request(live['baseUrl']+path, data=body.encode() if body else None, headers=headers)
    try:
        with urllib.request.urlopen(request,timeout=30) as response:
            status, data = response.status, response.read()
    except urllib.error.HTTPError as error:
        status, data = error.code, error.read()
    assert all(auth[role].encode() not in data for role in ['admin','reader'])
    name = f'{prefix}-{len(list(E.glob(prefix+"-*.bin"))):02d}.bin'
    assert not (E/name).exists()
    (E/name).write_bytes(data)
    records.append({'path':path,'requestXml':body,'role':role or 'anonymous','status':status,'body':name,'sha256':sha(E/name)})
    save()
    return status, data
def wrap(body):
    return '<wfs:Transaction service="WFS" version="1.1.0" xmlns:wfs="http://www.opengis.net/wfs" xmlns:gml="http://www.opengis.net/gml" xmlns:f="urn:qa" xmlns:ogc="http://www.opengis.net/ogc">'+body+'</wfs:Transaction>'
def insert(fid):
    return wrap('<wfs:Insert idgen="UseExisting"><f:assets gml:id='+quoteattr(fid)+'><f:label>fid_boundary_owned</f:label></f:assets></wfs:Insert>')
def failed(data):
    return any(node.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for node in ET.fromstring(data).iter())
cases = previous['cases'] if previous else []
def save():
    target.write_text(json.dumps({'candidate':artifact['sha256'],'referenceCodec':'reference-fid-boundaries.json','cases':cases,'requests':records,'baselineBefore':before,'baselineAfter':baseline(),'operatingDataTouched':False},indent=2)+'\n',encoding='utf-8',newline='\n')
for label, fid in [('public-prefix-overflow','a'*510+'.9'),('input-overflow','a'*511+'.9'),('plus-ambiguity','a+b.9'),('percent-ambiguity','a%20b.9'),('component-ambiguity','a.b.9')]:
    if any(case['name'] == label for case in cases):
        continue
    status,data = call('/ows', insert(fid))
    assert failed(data), (label,status)
    assert baseline() == before, label
    cases.append({'name':label,'rejected':True,'unchanged':True}); save()
for role in ['reader',None]:
    if any(case['name'] == (role or 'anonymous')+'-write-denied' for case in cases):
        continue
    status,data = call('/ows',insert('boundary_denied.9'),role)
    # Authentication middleware may return plain text rather than an OWS XML
    # exception. Prove denial by status and unchanged actual data, preserving body.
    assert status in [401,403] and b'fid_boundary_owned' not in data
    assert baseline() == before
    cases.append({'name':(role or 'anonymous')+'-write-denied','status':status,'unchanged':True});save()
# Full public512-byte identifier remains usable across insert, read and delete.
raw = 'a'*503+'.9'
fid = 'assets.'+raw
assert len(fid.encode()) == 512
status,data = call('/ows',insert(raw))
assert status == 200 and not failed(data)
returned = [n.attrib.get('fid') or n.attrib.get('rid') for n in ET.fromstring(data).iter() if n.tag.split('}')[-1] in ['FeatureId','ResourceId']]
assert returned == [fid]
query = urllib.parse.urlencode({'service':'WFS','version':'1.1.0','request':'GetFeature','typeName':'qa:assets','featureID':fid,'outputFormat':'application/json'})
status,data = call('/ows?'+query)
found = json.loads(data)['features']
assert status == 200 and len(found) == 1 and found[0]['id'] == fid and found[0]['properties']['tenant'] == raw.rsplit('.',1)[0]
status,data = call('/ows',wrap('<wfs:Delete typeName="f:assets"><ogc:Filter><ogc:FeatureId fid='+quoteattr(fid)+'/></ogc:Filter></wfs:Delete>'))
assert status == 200 and not failed(data)
assert baseline() == before
cases.append({'name':'public-512-byte-roundtrip','insertReadDelete':True,'baselineRestored':True});save()
print('Current Native public FID boundary HTTP workflow passed; all original three table hashes retained.')
