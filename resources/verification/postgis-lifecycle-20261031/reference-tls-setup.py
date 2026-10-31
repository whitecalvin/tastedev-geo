from pathlib import Path
import base64,json,urllib.request,urllib.error
E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());base=json.loads((E/'reference-tls-live.json').read_text())['baseUrl'];auth='Basic '+base64.b64encode(b'admin:geoserver').decode();records=[]
def call(path,method='GET',body=None):
 req=urllib.request.Request(base+path,data=json.dumps(body).encode() if body is not None else None,headers={'Authorization':auth,'Content-Type':'application/json'},method=method)
 try:
  with urllib.request.urlopen(req,timeout=45) as r:return r.status,r.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
params={'host':'localhost','port':str(d['port']),'database':'tastegeo_lifecycle_20261031','user':'life_app','dbtype':'postgis','schema':'sandbox','SSL mode':'VERIFY_FULL','Expose primary keys':'true','validate connections':'true','min connections':'0','max connections':'2','Connection timeout':'2'}
for path,method,body in [('/rest/workspaces','POST',{'workspace':{'name':'qa'}}),('/rest/namespaces/qa.json','PUT',{'namespace':{'prefix':'qa','uri':'urn:qa'}}),('/rest/workspaces/qa/datastores','POST',{'dataStore':{'name':'life','connectionParameters':params}}),('/rest/workspaces/qa/datastores/life/featuretypes','POST',{'featureType':{'name':'points','nativeName':'points','title':'Owned lifecycle points','srs':'EPSG:4326','enabled':True}})]:
 status,b=call(path,method,body);records.append({'path':path,'status':status});assert status in [200,201],(path,status,b[:200])
(E/'reference-tls-setup.json').write_text(json.dumps(records,indent=2)+'\n');print('Reference actual PostGIS layer published with explicit pool/validation settings.')
