from pathlib import Path
import json,urllib.request,urllib.parse,urllib.error,base64,sys,io,hashlib
import numpy as np,tifffile
E=Path(__file__).resolve().parent;state,phase=sys.argv[1:];folder=E/(phase+'-wcs-bodies');folder.mkdir(exist_ok=False);bases={'reference':json.loads((E/'reference-live.json').read_text())['baseUrl'],'native':json.loads((E/(state+'-live.json')).read_text())['baseUrl']};auth={'reference':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'native':json.loads((E/state/'auth.json').read_text())['admin']};cases=[]
for f in json.loads((E/'fixtures.json').read_text()):
 b=f['bounds'];bounds=[b['minx'],b['miny'],b['maxx'],b['maxy']]
 for width,height in [(8,6),(4,3)]:
  q={'SERVICE':'WCS','VERSION':'1.0.0','REQUEST':'GetCoverage','COVERAGE':'rasterqa:'+f['name'],'CRS':'EPSG:4326','BBOX':','.join(map(str,bounds)),'WIDTH':width,'HEIGHT':height,'FORMAT':'GeoTIFF'};pair={}
  for product,base in bases.items():
   key=f"{product}-{f['name']}-{width}x{height}"
   if phase!='before' and product=='reference':
    old=next(c for c in json.loads((E/'before-wcs.json').read_text())['cases'] if c['case']==key);status=old['status'];body=(E/'before-wcs-bodies'/(key+'.bin')).read_bytes()
   else:
    req=urllib.request.Request(base+'/wcs?'+urllib.parse.urlencode(q),headers={'Authorization':auth[product]})
    try:
     with urllib.request.urlopen(req,timeout=30) as r:status=r.status;body=r.read()
    except urllib.error.HTTPError as e:status=e.code;body=e.read()
   (folder/(key+'.bin')).write_bytes(body);entry={'case':key,'status':status,'sha256':hashlib.sha256(body).hexdigest()}
   try:
    with tifffile.TiffFile(io.BytesIO(body)) as t:values=t.asarray();entry['shape']=list(values.shape);entry['geotags']=t.geotiff_metadata;pair[product]=values
   except (ValueError,tifffile.TiffFileError):entry['rasterDecoded']=False
   cases.append(entry)
  if len(pair)==2:cases.append({'case':f['name']+'-'+str(width)+'-comparison','valuesEqual':bool(np.array_equal(pair['native'],pair['reference'],equal_nan=True))})
(E/(phase+'-wcs.json')).write_text(json.dumps({'cases':cases},indent=2,default=str)+'\n');print(json.dumps([c for c in cases if 'valuesEqual' in c or c.get('rasterDecoded') is False]))
