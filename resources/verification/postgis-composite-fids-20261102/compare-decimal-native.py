"""Current Native/fixed reference, identical published data and read requests."""
from pathlib import Path
import base64, decimal, hashlib, json, urllib.error, urllib.parse, urllib.request
import xml.etree.ElementTree as ET

E=Path(__file__).resolve().parent
a=json.loads((E/'artifact.json').read_text())
live=json.loads((E/'native-live.json').read_text())
assert live['nativeSha256']==a['sha256']
assert a['sha256'] not in ['c086d835b17189bb500efd1355d2600788f63fa3783fb8e710e80abbc9ca9940','7accb99b1858481290ca678741d0bd13663a87a2d5c014e8fc9438bd5996f2a3']
bases={'native':live['baseUrl'],'reference':json.loads((E/'reference-live.json').read_text())['baseUrl']}
assert all(base.startswith('http://127.0.0.1:') for base in bases.values())
n=json.loads((E/'private/native/auth.json').read_text()); r=json.loads((E/'private/reference-auth.json').read_text())
auth={'native':'Bearer '+n['reader'],'reference':'Basic '+base64.b64encode((r['readerUsername']+':'+r['readerPassword']).encode()).decode()}
prefix='decimal-http-'+a['sha256'][:8]
assert not (E/(prefix+'.json')).exists()
records=[]; cases=[]

def call(product,params,anonymous=False):
    path='/ows?'+urllib.parse.urlencode(params)
    request=urllib.request.Request(bases[product]+path,headers={} if anonymous else {'Authorization':auth[product]})
    try:
        with urllib.request.urlopen(request,timeout=40) as response: status,body=response.status,response.read()
    except urllib.error.HTTPError as error: status,body=error.code,error.read()
    assert all(secret.encode() not in body for secret in [n['admin'],n['reader'],r['readerPassword']])
    name=f'{prefix}-{len(records):02d}-{product}.bin'; assert not (E/name).exists(); (E/name).write_bytes(body)
    records.append({'product':product,'request':params,'anonymous':anonymous,'status':status,'body':name,'sha256':hashlib.sha256(body).hexdigest()})
    return status,body

def normalize(body):
    doc=json.loads(body,parse_float=decimal.Decimal)
    return sorted([{k:f[k] for k in ['id','properties','geometry']} for f in doc['features']],key=lambda f:f['id'])

for version in ['1.0.0','1.1.0','2.0.0']:
    for table,fid in [('assets','assets.assets.7'),('uuid_assets','uuid_assets.abcdefab-1234-5678-9abc-123456789abc.7'),('numeric_assets','numeric_assets.north.9007199254740993')]:
        for selected in [None,fid]:
            params={'service':'WFS','version':version,'request':'GetFeature','typeNames' if version=='2.0.0' else 'typeName':'qa:'+table,'outputFormat':'application/json'}
            if selected: params['featureID']=selected
            pair=[call(product,params) for product in ['native','reference']]
            statuses=[p[0] for p in pair]
            equal=statuses==[200,200] and normalize(pair[0][1])==normalize(pair[1][1])
            cases.append({'kind':'json','version':version,'table':table,'fid':selected,'statuses':statuses,'equal':equal})
    denied=[call(product,params,True)[0] for product in ['native','reference']]
    cases.append({'kind':'anonymous','version':version,'statuses':denied,'equal':denied==[401,401]})
    params={'service':'WFS','version':version,'request':'DescribeFeatureType','typeNames' if version=='2.0.0' else 'typeName':'qa:numeric_assets'}
    pair=[call(product,params) for product in ['native','reference']]
    types=[]
    for status,body in pair:
        root=ET.fromstring(body)
        types.append([node.attrib.get('type','').split(':')[-1] for node in root.iter() if node.tag.split('}')[-1]=='element' and node.attrib.get('name')=='amount'])
    cases.append({'kind':'decimal-schema','version':version,'statuses':[p[0] for p in pair],'types':types,'equal':[p[0] for p in pair]==[200,200] and types==[['decimal'],['decimal']]})

for filename,table in [('reference-integer-arithmetic.json','assets'),('reference-decimal-arithmetic.json','numeric_assets')]:
    for prior in json.loads((E/filename).read_text()):
        params={'service':'WFS','version':'2.0.0','request':'GetFeature','typeNames':'qa:'+table,'outputFormat':'application/json','CQL_FILTER':prior['expression']}
        pair=[call(product,params) for product in ['native','reference']]
        statuses=[p[0] for p in pair]
        equal=statuses==[200,200] and normalize(pair[0][1])==normalize(pair[1][1])
        cases.append({'kind':'typed-arithmetic','table':table,'filter':prior['expression'],'statuses':statuses,'equal':equal})

result={'candidate':a['sha256'],'version':a['version'],'reference':'43aad8a/fbf8bbc9 fixed GeoServer3.x','cases':cases,'records':records,'same':sum(c['equal'] for c in cases),'different':sum(not c['equal'] for c in cases),'operatingDataTouched':False,'actualBrowser':False,'fullProductQualification':False}
(E/(prefix+'.json')).write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n')
print(json.dumps({k:v for k,v in result.items() if k not in ['cases','records']}))
for case in cases:
    if not case['equal']:print(json.dumps(case))
