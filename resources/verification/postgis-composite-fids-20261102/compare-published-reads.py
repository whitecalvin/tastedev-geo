"""Read-only differential checks on owned, already published composite fixtures."""
from pathlib import Path
import base64, decimal, hashlib, json, urllib.error, urllib.parse, urllib.request

E = Path(__file__).resolve().parent
bases = {name:json.loads((E/(name+'-live.json')).read_text())['baseUrl'] for name in ['native','reference']}
assert all(base.startswith('http://127.0.0.1:') for base in bases.values())
n = json.loads((E/'private/native/auth.json').read_text())
r = json.loads((E/'private/reference-auth.json').read_text())
auth = {'native':'Bearer '+n['reader'], 'reference':'Basic '+base64.b64encode((r['readerUsername']+':'+r['readerPassword']).encode()).decode()}
records = []
assert not (E/'published-reads.json').exists(), 'Preserve prior attempt before resuming'

def fetch(product, parameters, anonymous=False):
    path = '/ows?'+urllib.parse.urlencode(parameters)
    request = urllib.request.Request(bases[product]+path,headers={} if anonymous else {'Authorization':auth[product]})
    try:
        with urllib.request.urlopen(request,timeout=40) as response:
            status, body = response.status, response.read()
    except urllib.error.HTTPError as failure:
        status, body = failure.code, failure.read()
    assert all(secret.encode() not in body for secret in [n['admin'],n['reader'],r['readerPassword']])
    name = f'published-read-{len(records):02d}-{product}.bin'
    (E/name).write_bytes(body)
    record = {'product':product,'request':parameters,'anonymous':anonymous,'status':status,'body':name,'sha256':hashlib.sha256(body).hexdigest()}
    records.append(record)
    return record,body

def features(body):
    document = json.loads(body,parse_float=decimal.Decimal)
    return sorted([{'id':f['id'],'properties':f['properties'],'geometry':f['geometry']} for f in document['features']],key=lambda f:f['id'])

cases = []
for version in ['1.0.0','1.1.0','2.0.0']:
    for fid in [None,'assets.north.7','assets.assets.7']:
        params = {'service':'WFS','version':version,'request':'GetFeature','typeNames' if version=='2.0.0' else 'typeName':'qa:assets','outputFormat':'application/json'}
        if fid:
            params['featureID'] = fid
        pair = [fetch(product,params) for product in ['native','reference']]
        statuses = [item[0]['status'] for item in pair]
        equal = statuses == [200,200] and features(pair[0][1]) == features(pair[1][1])
        cases.append({'version':version,'type':'qa:assets','fid':fid,'statuses':statuses,'equal':equal,'count':[len(features(item[1])) if item[0]['status']==200 else None for item in pair]})
    anon = [fetch(product,params,True) for product in ['native','reference']]
    cases.append({'version':version,'anonymous':True,'statuses':[item[0]['status'] for item in anon],'equal':all(item[0]['status']==401 for item in anon)})

for table,fid in [('uuid_assets','uuid_assets.abcdefab-1234-5678-9abc-123456789abc.7'),('numeric_assets','numeric_assets.north.9007199254740993')]:
    params = {'service':'WFS','version':'2.0.0','request':'GetFeature','typeNames':'qa:'+table,'featureID':fid,'outputFormat':'application/json'}
    pair = [fetch(product,params) for product in ['native','reference']]
    statuses = [item[0]['status'] for item in pair]
    equal = statuses == [200,200] and features(pair[0][1]) == features(pair[1][1])
    cases.append({'version':'2.0.0','type':'qa:'+table,'fid':fid,'statuses':statuses,'equal':equal,'count':[len(features(item[1])) if item[0]['status']==200 else None for item in pair]})

result = {'candidate':json.loads((E/'artifact.json').read_text())['sha256'],'serverAliasFixIncluded':False,'configurationParityClaimed':False,'cases':cases,'records':records,'equal':sum(c['equal'] for c in cases),'different':sum(not c['equal'] for c in cases),'operatingDataTouched':False}
(E/'published-reads.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n')
print(json.dumps({k:v for k,v in result.items() if k not in ['records','cases']}))
for case in cases:
    if not case['equal']:
        print(json.dumps(case))
