from pathlib import Path
import json,urllib.request,urllib.parse,urllib.error,base64,sys,io,hashlib
from PIL import Image
import numpy as np
E=Path(__file__).resolve().parent;state=sys.argv[1];phase=sys.argv[2];folder=E/(phase+'-bodies');folder.mkdir(exist_ok=False)
refs={'reference':json.loads((E/'reference-live.json').read_text())['baseUrl'],'native':json.loads((E/(state+'-live.json')).read_text())['baseUrl']};auth={'reference':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'native':json.loads((E/state/'auth.json').read_text())['admin']};fixtures=json.loads((E/'fixtures.json').read_text());results=[]
def request(product,path,method='GET',body=None,mime='application/json'):
 req=urllib.request.Request(refs[product]+path,data=json.dumps(body).encode() if isinstance(body,dict) else body,method=method,headers={'Authorization':auth[product],'Content-Type':mime})
 try:
  with urllib.request.urlopen(req,timeout=30) as r:return r.status,r.headers.get('Content-Type'),r.read()
 except urllib.error.HTTPError as e:return e.code,e.headers.get('Content-Type'),e.read()
sld=b'<StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld" xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><Name>store003_ramp</Name><UserStyle><Title>Fixed ramp</Title><FeatureTypeStyle><Rule><RasterSymbolizer><ColorMap><ColorMapEntry color="#000000" quantity="0"/><ColorMapEntry color="#ffffff" quantity="47"/></ColorMap></RasterSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>'
for product in refs:
 if phase=='before' or product=='native':
  status,_,b=request(product,'/rest/styles?name=store003_ramp','POST',sld,'application/vnd.ogc.sld+xml');assert status in [200,201],(product,status,b[:150])
for f in fixtures:
 name=f['name'];b=f['bounds'];bounds=[b['minx'],b['miny'],b['maxx'],b['maxy']]
 for width,height in [(8,6),(32,24)]:
  q={'SERVICE':'WMS','VERSION':'1.1.1','REQUEST':'GetMap','LAYERS':'rasterqa:'+name,'STYLES':'store003_ramp','SRS':'EPSG:4326','BBOX':','.join(map(str,bounds)),'WIDTH':width,'HEIGHT':height,'FORMAT':'image/png','TRANSPARENT':'true'};pair={}
  for product in refs:
   key=f'{product}-{name}-{width}x{height}';cached=next((c['result'] for c in json.loads((E/'before-results.json').read_text())['cases'] if c['case']==key),None) if phase!='before' and product=='reference' else None
   status,mime,body=(cached['status'],cached['mime'],(E/'before-bodies'/(key+'.bin')).read_bytes()) if cached else request(product,'/wms?'+urllib.parse.urlencode(q));(folder/(key+'.bin')).write_bytes(body);entry={'status':status,'mime':mime,'sha256':hashlib.sha256(body).hexdigest()}
   if status==200 and body.startswith(bytes.fromhex('89504e47')):pair[product]=np.array(Image.open(io.BytesIO(body)).convert('RGBA'));entry['size']=list(pair[product].shape)
   results.append({'case':key,'result':entry})
  if len(pair)==2:results.append({'case':name+'-'+str(width)+'-comparison','differentPixels':int(np.any(pair['native']!=pair['reference'],axis=2).sum()),'rgbDifferent':int(np.any(pair['native'][:,:,:3]!=pair['reference'][:,:,:3],axis=2).sum()),'alphaDifferent':int(np.any(pair['native'][:,:,3:]!=pair['reference'][:,:,3:],axis=2).sum())})
  for x,y in [(0,0),(width//2,height//2),(width-1,height-1)]:
   info=q|{'REQUEST':'GetFeatureInfo','QUERY_LAYERS':'rasterqa:'+name,'INFO_FORMAT':'application/json','X':x,'Y':y};values={}
   for product in refs:
    key=f'{product}-{name}-{width}-info-{x}-{y}';cached=next((c['result'] for c in json.loads((E/'before-results.json').read_text())['cases'] if c['case']==key),None) if phase!='before' and product=='reference' else None
    status,mime,body=(cached['status'],cached['mime'],(E/'before-bodies'/(key+'.bin')).read_bytes()) if cached else request(product,'/wms?'+urllib.parse.urlencode(info));(folder/(key+'.bin')).write_bytes(body);entry={'status':status,'mime':mime}
    try:
     data=json.loads(body);entry['features']=data.get('features');values[product]=entry['features']
    except ValueError:pass
    results.append({'case':key,'result':entry})
(E/(phase+'-results.json')).write_text(json.dumps({'cases':results,'state':state},indent=2)+'\n');print(json.dumps([x for x in results if 'differentPixels' in x]))
