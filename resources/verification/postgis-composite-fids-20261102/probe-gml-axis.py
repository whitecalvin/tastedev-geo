"""Read-only CRS lexical/profile matrix before changing GML coordinate serialization."""
from pathlib import Path
import base64,hashlib,json,urllib.request,urllib.error,urllib.parse
import xml.etree.ElementTree as ET
from xml.sax.saxutils import quoteattr
E=Path(__file__).resolve().parent
n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text())
bases={'native':n['baseUrl'],'reference':r['baseUrl']}
headers={'native':{'Authorization':'Bearer '+a['admin']},'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode()}}
prefix='gml-axis-'+n['nativeSha256'][:8];target=E/(prefix+'.json');assert not target.exists()
result={'nativeSha256':n['nativeSha256'],'reference':r,'requests':[],'cases':[],'status':'RUNNING'}
def save():target.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
for version in ['1.0.0','1.1.0','2.0.0']:
 for crs in [None,'EPSG:4326','urn:ogc:def:crs:EPSG::4326','urn:x-ogc:def:crs:EPSG:4326','http://www.opengis.net/def/crs/EPSG/0/4326','CRS:84','urn:ogc:def:crs:OGC:1.3:CRS84','EPSG:3857']:
  case={'version':version,'requestedSrsName':crs}
  fid='literal_assets.a,b.7'
  selection='<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:ResourceId rid='+quoteattr(fid)+'/></fes:Filter>' if version=='2.0.0' else '<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc"><ogc:FeatureId fid='+quoteattr(urllib.parse.quote(fid,safe='._-'))+'/></ogc:Filter>'
  params={'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,'TYPENAMES' if version=='2.0.0' else 'TYPENAME':'qa:literal_assets','FILTER':selection}
  if crs is not None:params['SRSNAME']=crs
  path='/ows?'+urllib.parse.urlencode(params)
  for product,base in bases.items():
   try:
    with urllib.request.urlopen(urllib.request.Request(base+path,headers=headers[product]),timeout=30) as response:status,raw=response.status,response.read()
   except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
   name=prefix+'-'+str(len(result['requests']))+'.xml';assert not(E/name).exists();(E/name).write_bytes(raw)
   root=ET.fromstring(raw);point=next((e for e in root.iter() if e.tag.split('}')[-1]=='Point'),None)
   case[product]={'status':status,'srsName':point.attrib.get('srsName') if point is not None else None,'coordinateText':next(((e.text or '').strip() for e in point if e.tag.split('}')[-1] in ['pos','coordinates']),None) if point is not None else None}
   result['requests'].append({'product':product,'path':path,'status':status,'body':name,'sha256':hashlib.sha256(raw).hexdigest()});save()
  result['cases'].append(case);save()
result['status']='OBSERVED';save()
for c in result['cases']:print(json.dumps(c,ensure_ascii=False))
