"""Read-only fixed stored-query baseline over the retained isolated catalog."""
from pathlib import Path
import base64,hashlib,json,urllib.request,urllib.error,urllib.parse
import xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent
n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text())
artifact=json.loads((E/'artifact.json').read_text())
if n['nativeSha256']!=artifact['sha256']:artifact=json.loads((E/('artifact-'+n['nativeSha256']+'.json')).read_text())
assert n['nativeSha256']==artifact['sha256']
assert hashlib.sha256(Path(artifact['path']).read_bytes()).hexdigest()==artifact['sha256']
for name,h in artifact['source'].items():
 p=Path(name)
 if hashlib.sha256(p.read_bytes()).hexdigest()!=h:p=E/'stored-query-before'/name
 assert hashlib.sha256(p.read_bytes()).hexdigest()==h,name
prefix='get-feature-by-id-namespace-resumed-'+n['nativeSha256'][:8];target=E/(prefix+'.json');assert not target.exists()
state={'status':'RUNNING','nativeSha256':n['nativeSha256'],'reference':r,'requests':[],'scope':'Read-only literal FID prefix versus XML/KVP namespace hints; before Native source verified with immutable artifact and preimages, current source differs'}
bases={'native':n['baseUrl'],'reference':r['baseUrl']}
headers={'native':{'Authorization':'Bearer '+a['admin']},'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode()}}
assert all(base.startswith('http://127.0.0.1:') for base in bases.values())
old_path=E/'get-feature-by-id-namespace-baseline-628931a0.json'
old=json.loads(old_path.read_text());assert old['status']=='FAILED' and len(old['requests'])==1
for request in old['requests']:assert hashlib.sha256((E/request['body']).read_bytes()).hexdigest()==request['sha256']
state['requests']=old['requests']
state['resumedFrom']={'record':old_path.name,'sha256':hashlib.sha256(old_path.read_bytes()).hexdigest(),'completedRequestsReused':len(old['requests'])}
query='urn:ogc:def:query:OGC-WFS::GetFeatureById'
cases=[]
for encoding in ['KVP','XML']:
 for id,prefix,namespace in [('qa:assets.north.7','qa','urn:wrong'),('alternate:assets.north.7','alternate','urn:qa')]:
  cases.append({'encoding':encoding,'id':id,'format':'application/json','prefix':prefix,'namespace':namespace})
def save():target.write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
local=lambda x:x.split('}')[-1]
try:
 for case in cases:
  for product,base in bases.items():
   if any(x['case']==case and x['product']==product for x in state['requests']):continue
   h=dict(headers[product]);body=None;path='/ows'
   if case['encoding']=='KVP':
    params={'SERVICE':'WFS','VERSION':'2.0.0','REQUEST':'GetFeature','STOREDQUERY_ID':query,'ID':case['id']}
    if case['format']:params['OUTPUTFORMAT']=case['format']
    params['NAMESPACES']='xmlns('+case['prefix']+','+case['namespace']+')'
    path+='?'+urllib.parse.urlencode(params)
   else:
    body=f'<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:{case["prefix"]}="{case["namespace"]}" service="WFS" version="2.0.0" outputFormat="application/json"><wfs:StoredQuery id="{query}"><wfs:Parameter name="id">{case["id"]}</wfs:Parameter></wfs:StoredQuery></wfs:GetFeature>'.encode();h['Content-Type']='application/xml'
   try:
    with urllib.request.urlopen(urllib.request.Request(base+path,data=body,headers=h),timeout=40) as response:status,raw,content_type=response.status,response.read(),response.headers.get('Content-Type')
   except urllib.error.HTTPError as ex:status,raw,content_type=ex.code,ex.read(),ex.headers.get('Content-Type')
   f=prefix+'-'+str(len(state['requests']))+'.bin';assert not(E/f).exists();(E/f).write_bytes(raw)
   summary={}
   if raw.lstrip().startswith(b'<'):
    root=ET.fromstring(raw);summary={'root':local(root.tag),'exceptions':[dict(e.attrib) for e in root.iter() if local(e.tag) in ['Exception','ServiceException']]}
   else:
    j=json.loads(raw);summary={'root':j.get('type'),'featureCount':len(j.get('features',[]))}
   state['requests'].append({'case':case,'product':product,'path':path,'requestXml':None if body is None else body.decode(),'status':status,'contentType':content_type,'body':f,'sha256':hashlib.sha256(raw).hexdigest(),'summary':summary});save()
 state['status']='OBSERVED';save()
 print(json.dumps([{'case':x['case'],'product':x['product'],'status':x['status'],'summary':x['summary']} for x in state['requests']]))
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));save();raise
