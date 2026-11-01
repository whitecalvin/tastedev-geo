from pathlib import Path
import json,urllib.request,urllib.error,base64,time,numpy as np,tifffile,hashlib
E=Path(__file__).resolve().parent;deadline=time.monotonic()+120
while not (E/'reference-live.json').exists():
 assert time.monotonic()<deadline;time.sleep(.5)
base=json.loads((E/'reference-live.json').read_text())['baseUrl'];auth='Basic '+base64.b64encode(b'admin:geoserver').decode();data=E/'reference/data';fixtures=data/'coverages/store003';fixtures.mkdir(parents=True,exist_ok=False)
records=[]
def call(path,body,method='POST',mime='application/json'):
 req=urllib.request.Request(base+path,data=json.dumps(body).encode() if not isinstance(body,bytes) else body,method=method,headers={'Authorization':auth,'Content-Type':mime})
 try:
  with urllib.request.urlopen(req,timeout=40) as r:return r.status,r.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
assert call('/rest/workspaces',{'workspace':{'name':'rasterqa'}})[0]==201
assert call('/rest/namespaces/rasterqa.json',{'namespace':{'prefix':'rasterqa','uri':'urn:rasterqa'}},'PUT')[0]==200
for name,kind,x,y in [('area',1,126,38),('point',2,126,38),('equiv',1,125.875,38.125),('nan',1,126,38)]:
 values=np.arange(48,dtype=np.float32 if name=='nan' else np.uint8).reshape(6,8)
 tags=[(33550,'d',3,(.25,.25,0),False),(33922,'d',6,(0,0,0,x,y,0),False),(34735,'H',16,(1,1,0,3,1024,0,1,2,1025,0,1,kind,2048,0,1,4326),False)]
 if name=='nan':values[:2,:2]=np.nan;tags.append((42113,'s',4,'nan'+chr(0),False))
 p=fixtures/(name+'.tif');p.write_bytes((Path.cwd()/'resources/verification/store003-20261101'/('fixture-'+name+'.bin')).read_bytes())
 assert call('/rest/workspaces/rasterqa/coveragestores',{'coverageStore':{'name':name,'type':'GeoTIFF','enabled':True,'url':'file:coverages/store003/'+name+'.tif','workspace':{'name':'rasterqa'}}})[0]==201
 status,body=call('/rest/workspaces/rasterqa/coveragestores/'+name+'/coverages',{'coverage':{'name':name,'nativeName':name,'srs':'EPSG:4326','enabled':True}});assert status in [200,201],(name,status)
 records.append({'name':name,'rasterType':kind,'tie':[x,y],'sourceSha256':hashlib.sha256(p.read_bytes()).hexdigest(),'status':status})
 req=urllib.request.Request(base+'/rest/workspaces/rasterqa/coveragestores/'+name+'/coverages/'+name+'.json',headers={'Authorization':auth})
 with urllib.request.urlopen(req,timeout=30) as r:description=json.loads(r.read())
 records[-1]['bounds']=description['coverage']['nativeBoundingBox']
(E/'fixtures.json').write_text(json.dumps(records,indent=2)+'\n');print(json.dumps(records),flush=True)
