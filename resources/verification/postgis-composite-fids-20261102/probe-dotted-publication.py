"""Owned alias only: public dotted names and by-ID routing; no feature writes."""
from pathlib import Path
import base64,hashlib,json,urllib.request,urllib.error,urllib.parse
E=Path(__file__).resolve().parent
n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text())
bases={'native':n['baseUrl'],'reference':r['baseUrl']};assert all(u.startswith('http://127.0.0.1:') for u in bases.values())
headers={'native':{'Authorization':'Bearer '+a['admin'],'Content-Type':'application/json'},'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':'application/json'}}
name='fid.parts_20261106';store='composite_visibility_20261103';path='/rest/workspaces/qa/datastores/'+store+'/featuretypes';prefix='dotted-publication-'+n['nativeSha256'][:8];target=E/(prefix+'.json');assert not target.exists();state={'nativeSha256':n['nativeSha256'],'reference':r,'scope':'Owned temporary alias over existing assets; full/FID/stored-query reads only','requests':[],'cases':[],'created':[],'status':'RUNNING'}
def save():target.write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def call(product,path,method='GET',body=None):
 data=json.dumps(body).encode() if body is not None else None
 try:
  with urllib.request.urlopen(urllib.request.Request(bases[product]+path,data=data,method=method,headers=headers[product]),timeout=30) as response:status,raw=response.status,response.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 f=prefix+'-'+str(len(state['requests']))+'.bin';assert not(E/f).exists();(E/f).write_bytes(raw);state['requests'].append({'product':product,'path':path,'method':method,'request':body,'status':status,'body':f,'sha256':hashlib.sha256(raw).hexdigest()});save();return status,raw
try:
 for product in bases:
  status,raw=call(product,path+'/'+name+'.json');assert status==404,(product,status)
 for product in bases:
  status,raw=call(product,path+'.json','POST',{'featureType':{'name':name,'nativeName':'assets','srs':'EPSG:4326'}});assert status==201,(product,status,raw[:200]);state['created'].append(product);save()
 for version in ['1.0.0','1.1.0','2.0.0']:
  case={'version':version}
  for product in bases:
   params={'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,'TYPENAMES' if version=='2.0.0' else 'TYPENAME':'qa:'+name,'OUTPUTFORMAT':'application/json'}
   status,raw=call(product,'/ows?'+urllib.parse.urlencode(params));full={'status':status};detail={}
   if raw.lstrip().startswith(b'{'):
    doc=json.loads(raw);full['ids']=[f['id'] for f in doc.get('features',[])];full['properties']=[f['properties'] for f in doc.get('features',[])]
    if full['ids']:
     fid=full['ids'][0];q=dict(params);q['RESOURCEID' if version=='2.0.0' else 'FEATUREID']=fid
     st,body=call(product,'/ows?'+urllib.parse.urlencode(q));detail['explicit']={'status':st,'document':json.loads(body) if body.lstrip().startswith(b'{') else None}
     if version=='2.0.0':
      q={'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,'STOREDQUERY_ID':'urn:ogc:def:query:OGC-WFS::GetFeatureById','ID':fid,'OUTPUTFORMAT':'application/json'}
      st,body=call(product,'/ows?'+urllib.parse.urlencode(q));detail['stored']={'status':st,'document':json.loads(body) if body.lstrip().startswith(b'{') else None}
   case[product]={'full':full,**detail}
  state['cases'].append(case);save()
 state['status']='OBSERVED';save();print(json.dumps({'status':state['status'],'cases':state['cases']},ensure_ascii=False))
finally:
 for product in state['created']:
  st,_=call(product,'/rest/layers/'+urllib.parse.quote('qa:'+name,safe='')+'.json','DELETE');assert st in [200,404]
  st,_=call(product,path+'/'+name+'.json','DELETE');assert st in [200,404]
  st,_=call(product,path+'/'+name+'.json');assert st==404
 state['ownedAliasRemoved']=True;save()
