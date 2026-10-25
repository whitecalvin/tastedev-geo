import json,urllib.request,urllib.error,urllib.parse,time,base64
from pathlib import Path
r=Path('/mnt/data/build/tastegeo-raster-colormap-20261024');d=r/'reference-data';f=json.loads((r/'fixtures.json').read_text());base='http://127.0.0.1:18983/geoserver/rest';auth='Basic '+base64.b64encode(b'admin:geoserver').decode()
def call(path,payload=None,method=None,ctype='application/json'):
 req=urllib.request.Request(base+path,data=payload if isinstance(payload,bytes) else json.dumps(payload).encode() if payload is not None else None,method=method,headers={'Authorization':auth,'Content-Type':ctype})
 with urllib.request.urlopen(req,timeout=30) as response:return response.status,response.read()
for _ in range(100):
 try:call('/workspaces.json');break
 except Exception:time.sleep(.2)
operations=[]
for style in f['styles']:
 status,_=call('/styles?name='+style['name'],style['sld'].encode(),ctype='application/vnd.ogc.sld+xml');operations.append({'style':style['name'],'status':status})
for name in ['cm_fixture','cm_nan_fixture']:
 status,_=call('/workspaces/sf/coveragestores',{'coverageStore':{'name':name,'type':'GeoTIFF','enabled':True,'url':'file:coverages/'+name+'/'+name+'.tif','workspace':{'name':'sf'}}});operations.append({'store':name,'status':status})
 status,_=call('/workspaces/sf/coveragestores/'+name+'/coverages',{'coverage':{'name':name,'nativeName':name,'srs':'EPSG:4326','enabled':True}});operations.append({'coverage':name,'status':status})
 call('/layers/sf:'+name,{'layer':{'defaultStyle':{'name':'cm_ramp_opaque'},'styles':{'style':[{'name':s['name']} for s in f['styles']]},'queryable':True}},method='PUT')
paths=[]
for style in f['styles']:
 for suffix in ['.xml','.sld']:paths.append(d/'styles'/(style['name']+suffix))
for name in ['cm_fixture','cm_nan_fixture']:paths.extend((d/'workspaces/sf'/name).rglob('*.xml'))
print(json.dumps({'operations':operations,'files':[{'path':str(p.relative_to(d)),'text':p.read_text()} for p in paths]}))
