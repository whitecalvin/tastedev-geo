from pathlib import Path
import base64,json,urllib.request,urllib.error,urllib.parse,hashlib
E=Path(__file__).resolve().parent;pg=json.loads((E/'private/environment.json').read_text());base=json.loads((E/'reference-live.json').read_text())['baseUrl'];cases=[]
auth='Basic '+base64.b64encode(b'admin:geoserver').decode()
def call(path,method='GET',body=None):
 req=urllib.request.Request(base+path,data=json.dumps(body).encode() if body is not None else None,headers={'Authorization':auth,'Content-Type':'application/json'},method=method)
 try:
  with urllib.request.urlopen(req,timeout=60) as r:return r.status,r.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
for path,method,body in [('/rest/workspaces','POST',{'workspace':{'name':'qa'}}),('/rest/workspaces/qa/datastores','POST',{'dataStore':{'name':'pg','connectionParameters':{'host':'127.0.0.1','port':str(pg['port']),'database':'tastegeo_discovery_20261031','user':'store_app','dbtype':'postgis','schema':'discovery','Expose primary keys':'true'}}})]:
 status,b=call(path,method,body);assert status in [200,201],(path,status);cases.append({'setup':path,'status':status})
for table in ['included','aaa_composite']:
 status,b=call('/rest/workspaces/qa/datastores/pg/featuretypes','POST',{'featureType':{'name':table,'nativeName':table,'srs':'EPSG:4326','enabled':True}});assert status==201,(table,status,b[:200]);cases.append({'publish':table,'status':status})
 for version in ['1.0.0','1.1.0','2.0.0']:
  for fid in [None, table+'.7' if table=='included' else table+'.1.2']:
   params={'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,'TYPENAMES':'qa:'+table,'OUTPUTFORMAT':'application/json'}
   if fid:params['FEATUREID']=fid
   status,b=call('/wfs?'+urllib.parse.urlencode(params));name=table+'-'+version+('-fid' if fid else '-all');(E/('reference-'+name+'.json')).write_bytes(b)
   d=json.loads(b);ids=sorted(f['id'] for f in d['features']);expected=[fid] if fid else [table+'.7',table+'.8'] if table=='included' else [table+'.1.1',table+'.1.2'];assert status==200 and ids==expected,(name,status,ids,expected)
   cases.append({'case':name,'status':status,'ids':ids,'sha256':hashlib.sha256(b).hexdigest()})
(E/'reference-results.json').write_text(json.dumps({'pass':True,'reference':'3.1.0-SNAPSHOT/43aad8a source; fbf8bbc9 stock core runtime','applicationRole':'non-superuser store_app','cases':cases,'boundary':'INCLUDE is not part of FID; GeoServer composite FIDs are supported, current Native single-key profile rejects them explicitly.'},indent=2)+'\n');print('Reference primary key and FID cases PASS',len(cases))
