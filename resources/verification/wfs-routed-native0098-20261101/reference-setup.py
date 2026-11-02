from pathlib import Path
import sys,json,base64,urllib.request,urllib.error,xml.etree.ElementTree as ET
R=Path.cwd()/'resources/verification/wfs-routed-native0098-20261101';base=json.loads((R/'reference-live.json').read_text())['baseUrl'];pg=json.loads((R/'database.json').read_text())
auth='Basic '+base64.b64encode(b'admin:geoserver').decode()
def call(path,method='GET',body=None):
 h={'Authorization':auth,'Content-Type':'application/json'};req=urllib.request.Request(base+path,data=json.dumps(body).encode() if body is not None else None,headers=h,method=method)
 try:
  with urllib.request.urlopen(req,timeout=60) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
steps=[]
resume="--resume-user" in sys.argv
for path,body in [('/rest/workspaces',{'workspace':{'name':'qa'}}),('/rest/namespaces/qa.json',{'namespace':{'prefix':'qa','uri':'urn:qa'}}),('/rest/workspaces/qa/datastores',{'dataStore':{'name':'pg','connectionParameters':{'host':'127.0.0.1','port':str(pg['port']),'database':pg['database'],'user':'wfs_routed_0098_app','dbtype':'postgis','schema':'reference','Expose primary keys':'true'}}}),('/rest/workspaces/qa/datastores/pg/featuretypes',{'featureType':{'name':'points','nativeName':'points','title':'Policy points','srs':'EPSG:4326','enabled':True}})]:
 method='PUT' if '/namespaces/' in path else 'POST'
 if resume:continue
 status,b=call(path,method,body);steps.append({'path':path,'status':status});assert status in [200,201],(path,status,b[:400])
status,b=call('/rest/security/usergroup/service/default/users','POST',{'user':{'userName':'reader','password':'isolated-reader-only','enabled':True}});steps.append({'user':'reader','status':status});assert status in [200,201],b[:400]
(R/'reference-setup.json').write_text(json.dumps(steps,indent=2)+'\n')
print('Reference workspace and writable PostGIS layer published')
