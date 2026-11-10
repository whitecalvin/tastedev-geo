"""Read-only ordinary versus fixed stored-query qualified FID behavior."""
from pathlib import Path
import base64,hashlib,json,urllib.request,urllib.error,urllib.parse
import xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text())
artifact=json.loads((E/'artifact.json').read_text())
if artifact['sha256']!=n['nativeSha256']:artifact=json.loads((E/('artifact-'+n['nativeSha256']+'.json')).read_text())
assert hashlib.sha256(Path(artifact['path']).read_bytes()).hexdigest()==n['nativeSha256']
prefix='qualified-fid-baseline-'+n['nativeSha256'][:8];out=E/(prefix+'.json');assert not out.exists()
state={'status':'RUNNING','nativeSha256':n['nativeSha256'],'reference':r,'requests':[],'scope':'Read-only namespace-qualified versus emitted local FIDs; ordinary KVP/XML and fixed stored query'}
bases={'native':n['baseUrl'],'reference':r['baseUrl']};assert all(b.startswith('http://127.0.0.1:') for b in bases.values())
headers={'native':{'Authorization':'Bearer '+a['admin']},'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode()}}
cases=[]
for version in ['1.0.0','1.1.0','2.0.0']:
 for encoding in ['KVP','XML']:
  for id in ['assets.north.7','qa:assets.north.7']:cases.append({'version':version,'encoding':encoding,'id':id,'stored':False,'format':'application/json'})
for format in [None,'application/json']:cases.append({'version':'2.0.0','encoding':'KVP','id':'qa:assets.north.7','stored':True,'format':format})
def save():out.write_text(json.dumps(state,indent=2)+'\n')
local=lambda x:x.split('}')[-1]
try:
 for case in cases:
  for product,base in bases.items():
   h=dict(headers[product]);body=None;path='/ows';version=case['version']
   if case['encoding']=='KVP':
    params={'SERVICE':'WFS','VERSION':version,'REQUEST':'GetFeature'}
    if case['stored']:params.update(STOREDQUERY_ID='urn:ogc:def:query:OGC-WFS::GetFeatureById',ID=case['id'])
    else:params.update({('TYPENAMES' if version=='2.0.0' else 'TYPENAME'):'qa:assets',('RESOURCEID' if version=='2.0.0' else 'FEATUREID'):case['id']})
    if case['format']:params['OUTPUTFORMAT']=case['format']
    path+='?'+urllib.parse.urlencode(params)
   else:
    ns='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs';fns='http://www.opengis.net/fes/2.0' if version=='2.0.0' else 'http://www.opengis.net/ogc'
    selector=f'<f:ResourceId rid="{case["id"]}"/>' if version=='2.0.0' else f'<f:FeatureId fid="{case["id"]}"/>'
    type_attribute='typeNames' if version=='2.0.0' else 'typeName'
    body=f'<wfs:GetFeature xmlns:wfs="{ns}" xmlns:f="{fns}" xmlns:q="urn:qa" service="WFS" version="{version}" outputFormat="application/json"><wfs:Query {type_attribute}="q:assets"><f:Filter>{selector}</f:Filter></wfs:Query></wfs:GetFeature>'.encode();h['Content-Type']='application/xml'
   try:
    with urllib.request.urlopen(urllib.request.Request(base+path,data=body,headers=h),timeout=40) as response:status,raw=response.status,response.read()
   except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
   f=prefix+'-'+str(len(state['requests']))+'.bin';assert not(E/f).exists();(E/f).write_bytes(raw)
   if raw.lstrip().startswith(b'<'):
    root=ET.fromstring(raw);summary={'root':local(root.tag),'exceptions':[dict(e.attrib) for e in root.iter() if local(e.tag) in ['Exception','ServiceException']]}
   else:
    j=json.loads(raw);summary={'root':j.get('type'),'featureCount':len(j.get('features',[])),'ids':[f['id'] for f in j.get('features',[])]}
   state['requests'].append({'case':case,'product':product,'path':path,'requestXml':None if body is None else body.decode(),'status':status,'body':f,'sha256':hashlib.sha256(raw).hexdigest(),'summary':summary});save()
 state['status']='OBSERVED';save()
 print(json.dumps([{'case':x['case'],'product':x['product'],'status':x['status'],'summary':x['summary']} for x in state['requests']]))
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));save();raise
