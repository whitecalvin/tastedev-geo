"""Read-only KVP BBOX defaults versus explicit CRS syntax on owned rows."""
from pathlib import Path
import base64,hashlib,json,urllib.request,urllib.error,urllib.parse
E=Path(__file__).resolve().parent
n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text())
bases={'native':n['baseUrl'],'reference':r['baseUrl']};headers={'native':{'Authorization':'Bearer '+a['admin']},'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode()}}
prefix='wfs-bbox-axis-'+n['nativeSha256'][:8];target=E/(prefix+'.json')
if target.exists():
 result=json.loads(target.read_text());assert result['status']=='RUNNING' and result['nativeSha256']==n['nativeSha256']
 assert result['reference']['source']==r['source'] and result['reference']['runtimeRevision']==r['runtimeRevision']
 archive=E/(prefix+'-before-reference-resume.json');assert not archive.exists();archive.write_bytes(target.read_bytes())
 result['referenceResume']=r;result['cases']=[]
else:result={'nativeSha256':n['nativeSha256'],'reference':r,'requests':[],'cases':[],'status':'RUNNING'}
def save():target.write_text(json.dumps(result,indent=2)+'\n')
frames=[('default-xy','126.9,36.9,127.1,37.1',None),('default-yx','36.9,126.9,37.1,127.1',None),
 ('short-xy','126.9,36.9,127.1,37.1,EPSG:4326',None),('strict-yx','36.9,126.9,37.1,127.1,urn:ogc:def:crs:EPSG::4326',None),
 ('legacy-yx','36.9,126.9,37.1,127.1,urn:x-ogc:def:crs:EPSG:4326',None),
 ('output-3857-default','14130000,4430000,14140000,4440000','EPSG:3857')]
for version in ['1.0.0','1.1.0','2.0.0']:
 for name,bbox,output_crs in frames:
  case={'version':version,'frame':name}
  params={'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,'TYPENAMES' if version=='2.0.0' else 'TYPENAME':'qa:literal_assets','OUTPUTFORMAT':'application/json','BBOX':bbox}
  if output_crs:params['SRSNAME']=output_crs
  path='/ows?'+urllib.parse.urlencode(params)
  for product,base in bases.items():
   prior=[record for record in result['requests'] if record['product']==product and record['path']==path]
   assert len(prior)<=1
   if prior:
    record=prior[0];raw=(E/record['body']).read_bytes();assert hashlib.sha256(raw).hexdigest()==record['sha256'];status=record['status']
   else:
    try:
     with urllib.request.urlopen(urllib.request.Request(base+path,headers=headers[product]),timeout=30) as response:status,raw=response.status,response.read()
    except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
    file=prefix+'-'+str(len(result['requests']))+'.bin';assert not(E/file).exists();(E/file).write_bytes(raw)
    result['requests'].append({'product':product,'path':path,'status':status,'body':file,'sha256':hashlib.sha256(raw).hexdigest()});save()
   try:body=json.loads(raw);count=len(body['features'])
   except (ValueError,KeyError):count=None
   case[product]={'status':status,'count':count};save()
  result['cases'].append(case);save()
result['status']='OBSERVED';save()
for case in result['cases']:print(json.dumps(case))
