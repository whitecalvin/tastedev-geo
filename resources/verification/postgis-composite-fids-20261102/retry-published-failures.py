"""Recheck only the changed FEATUREID cases and REST aliases on the new Native."""
from pathlib import Path
import base64, decimal, hashlib, json, urllib.error, urllib.parse, urllib.request

E = Path(__file__).resolve().parent
old = json.loads((E/'published-reads.json').read_text())
artifact = json.loads((E/'artifact.json').read_text())
assert artifact['sha256'] != old['candidate']
assert json.loads((E/'native-live.json').read_text())['nativeSha256'] == artifact['sha256']
bases = {name:json.loads((E/(name+'-live.json')).read_text())['baseUrl'] for name in ['native','reference']}
assert all(base.startswith('http://127.0.0.1:') for base in bases.values())
n = json.loads((E/'private/native/auth.json').read_text())
r = json.loads((E/'private/reference-auth.json').read_text())
auth = {'native':'Bearer '+n['reader'],'reference':'Basic '+base64.b64encode((r['readerUsername']+':'+r['readerPassword']).encode()).decode()}
assert not (E/'published-failures-retry.json').exists()
records = []

def request(product, path, authorization, method='GET', body=None):
    req = urllib.request.Request(bases[product]+path,headers={'Authorization':authorization,'Content-Type':'application/json'},method=method,data=body)
    try:
        with urllib.request.urlopen(req,timeout=30) as response:
            status,data = response.status,response.read()
    except urllib.error.HTTPError as error:
        status,data = error.code,error.read()
    assert all(secret.encode() not in data for secret in [n['admin'],n['reader'],r['readerPassword']])
    name = f'published-retry-{len(records):02d}-{product}.bin'
    (E/name).write_bytes(data)
    records.append({'product':product,'path':path,'method':method,'status':status,'body':name,'sha256':hashlib.sha256(data).hexdigest()})
    return status,data

cases = []
for previous in [item for item in old['records'] if item['product']=='native' and item['status']==400 and not item['anonymous']]:
    path = '/ows?'+urllib.parse.urlencode(previous['request'])
    pair = [request(product,path,auth[product]) for product in ['native','reference']]
    assert [item[0] for item in pair] == [200,200]
    features = [[{key:f[key] for key in ['id','geometry','properties']} for f in json.loads(item[1],parse_float=decimal.Decimal)['features']] for item in pair]
    ids = [[f['id'] for f in fs] for fs in features]
    assert len(ids[0]) == len(ids[1]) == 1 and ids[0] == ids[1]
    cases.append({'request':previous['request'],'statuses':[200,200],'fidAndCountEqual':True,'propertiesAndGeometryEqual':features[0]==features[1]})

aliases = []
for path in ['/rest/workspaces','/rest/namespaces','/rest/workspaces/qa/datastores','/rest/workspaces/qa/datastores/composite_pg/featuretypes']:
    status,_ = request('native',path,'Bearer '+n['admin'])
    assert status == 200,(path,status)
    aliases.append({'path':path,'status':status})
document = json.dumps({'dataStore':{'name':'composite_pg','type':'PostGIS','connectionParameters':{'secretReference':{'string':'POSTGIS_URL'},'schema':{'string':'composite'}}}}).encode()
denied,_ = request('native','/rest/workspaces/qa/datastores',auth['native'],'POST',document)
assert denied == 403,denied
result = {'candidate':artifact['sha256'],'previousCandidate':old['candidate'],'changedCases':cases,'nativeRestAliases':aliases,'readerCreateDenied':denied,'remainingNumericPropertyDifference':sum(not case['propertiesAndGeometryEqual'] for case in cases),'operatingDataTouched':False}
(E/'published-failures-retry.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n')
print(json.dumps({'candidate':artifact['sha256'],'featureIdRequestsNow200':len(cases),'exactFeaturePairs':sum(case['propertiesAndGeometryEqual'] for case in cases),'remainingNumericPropertyDifference':result['remainingNumericPropertyDifference'],'nativeAliasGets200':len(aliases),'readerCreateDenied':denied}))
