from pathlib import Path
import json,os,base64,urllib.request,urllib.error,re,hashlib
r=Path('/mnt/data/build/tastegeo-catalog-visibility-20261030');os.environ['TMPDIR']=str(r);p=json.loads((r/'process.json').read_text());base=f"http://127.0.0.1:{p['port']}/geoserver";admin='Basic '+base64.b64encode(b'admin:geoserver').decode();reader='Basic '+base64.b64encode(b'visibility_reader:isolated-visibility-reader').decode()
def call(path,method='GET',body=None,auth=admin):
 h={'content-type':'application/json'}
 if auth:h['Authorization']=auth
 q=urllib.request.Request(base+path,data=json.dumps(body).encode() if body is not None else None,headers=h,method=method)
 try:
  with urllib.request.urlopen(q,timeout=60) as v:return v.status,dict(v.headers),v.read()
 except urllib.error.HTTPError as e:return e.code,dict(e.headers),e.read()
queries={'wmsCapabilities': '/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetCapabilities', 'wfsCapabilities': '/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetCapabilities', 'describePrivate': '/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=DescribeFeatureType&TYPENAMES=ne:countries', 'featuresPrivate': '/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=ne:countries&COUNT=1&OUTPUTFORMAT=application/json', 'mapPrivate': '/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ne:countries&STYLES=&CRS=EPSG:4326&BBOX=-90,-180,90,180&WIDTH=32&HEIGHT=32&FORMAT=image/png', 'restList': '/rest/layers.json', 'restPrivate': '/rest/layers/ne:countries.json', 'legendPrivate': '/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetLegendGraphic&LAYER=ne:countries&FORMAT=image/png', 'infoPrivate': '/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetFeatureInfo&LAYERS=ne:countries&QUERY_LAYERS=ne:countries&STYLES=&CRS=EPSG:4326&BBOX=-90,-180,90,180&WIDTH=32&HEIGHT=32&I=16&J=16&FORMAT=image/png&INFO_FORMAT=application/json', 'wcsCapabilities': '/wcs?SERVICE=WCS&VERSION=2.0.1&REQUEST=GetCapabilities', 'describeCoveragePrivate': '/wcs?SERVICE=WCS&VERSION=2.0.1&REQUEST=DescribeCoverage&COVERAGEID=nurc__Img_Sample', 'coveragePrivate': '/wcs?SERVICE=WCS&VERSION=2.0.1&REQUEST=GetCoverage&COVERAGEID=nurc__Img_Sample&FORMAT=image/tiff', 'publicFeatures': '/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=sf:roads&COUNT=1&OUTPUTFORMAT=application/json', 'publicMap': '/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=sf:roads&STYLES=&CRS=EPSG:4326&BBOX=37,-104,38,-103&WIDTH=32&HEIGHT=32&FORMAT=image/png'}
results=[]
for mode in ['HIDE','CHALLENGE','MIXED']:
 assert call('/rest/security/acl/catalog.json','PUT',{'mode':mode})[0]==200
 for actor,auth in [('anonymous',None),('reader',reader),('admin',admin)]:
  for name,path in queries.items():
   status,h,body=call(path,auth=auth);text=body.decode('utf-8',errors='replace');out=r/'responses'/mode/actor;out.mkdir(parents=True,exist_ok=True);(out/(name+'.bin')).write_bytes(body)
   results.append({'mode':mode,'actor':actor,'case':name,'status':status,'challenge':h.get('WWW-Authenticate',h.get('Www-Authenticate')),'privateListed':('nurc__Img_Sample' in text if name=='wcsCapabilities' else 'ne:countries' in text),'exceptionCodes':re.findall(r'(?:exceptionCode|code)="([^"]+)"',text),'sha256':hashlib.sha256(body).hexdigest()})
(r/'reference-final-results.json').write_text(json.dumps({'queries':queries,'cases':results},indent=2));print(json.dumps({'cases':len(results),'sourceVersion':'2.27.1'}))


import zipfile
with zipfile.ZipFile(r/"reference-responses.zip","w",zipfile.ZIP_DEFLATED) as z:
 for item in (r/"responses").rglob("*.bin"):z.write(item,str(item.relative_to(r)))
