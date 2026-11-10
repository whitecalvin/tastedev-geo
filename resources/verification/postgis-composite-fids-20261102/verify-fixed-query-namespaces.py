"""Replay exact stored-query requests against a newly built owned Native."""
from pathlib import Path
import hashlib,json,urllib.request,urllib.error
from decimal import Decimal
import xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;n=json.loads((E/'native-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text())
artifact=json.loads((E/'artifact.json').read_text());sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert n['nativeSha256']==artifact['sha256'] and sha(Path(artifact['path']))==artifact['sha256']
for name,h in artifact['source'].items():assert sha(Path(name))==h,name
baseline_path=E/'get-feature-by-id-namespace-resumed-628931a0.json';baseline=json.loads(baseline_path.read_text());assert baseline['status']=='OBSERVED'
reference=[x for x in baseline['requests'] if x['product']=='reference'];assert len(reference)==4
for x in reference:assert sha(E/x['body'])==x['sha256']
prefix='fixed-query-namespaces-'+n['nativeSha256'][:8];out=E/(prefix+'.json');assert not out.exists()
state={'status':'RUNNING','nativeSha256':n['nativeSha256'],'sourceMatchesArtifact':True,'referenceRecord':baseline_path.name,'referenceRecordSha256':sha(baseline_path),'liveReferenceRequests':0,'requests':[],'comparison':'HTTP, exception code/locator and feature ID/properties/geometry; not whole XML schema or exception prose'}
local=lambda x:x.split('}')[-1]
def normalize(raw):
 if not raw.lstrip().startswith(b'<'):
  j=json.loads(raw,parse_float=Decimal)
  return {'type':j['type'],'features':[{k:f[k] for k in ['id','geometry','properties']} for f in j.get('features',[])]}
 root=ET.fromstring(raw)
 exceptions=[dict(e.attrib) for e in root.iter() if local(e.tag) in ['Exception','ServiceException']]
 if exceptions:return {'root':root.tag,'exceptions':exceptions}
 props={}
 for e in root:
  if e.tag.startswith('{http://www.opengis.net/gml'):continue
  props[e.tag]=[(x.tag,(x.text or '').strip(),dict(x.attrib)) for x in e.iter() if len(x)==0]
 return {'root':root.tag,'id':root.attrib.get('{http://www.opengis.net/gml/3.2}id'),'properties':props}
try:
 for expected in reference:
  h={'Authorization':'Bearer '+a['admin']};body=expected['requestXml']
  if body is not None:h['Content-Type']='application/xml'
  try:
   with urllib.request.urlopen(urllib.request.Request(n['baseUrl']+expected['path'],data=None if body is None else body.encode(),headers=h),timeout=40) as r:status,raw=r.status,r.read()
  except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
  f=prefix+'-'+str(len(state['requests']))+'.bin';assert not(E/f).exists();(E/f).write_bytes(raw)
  case={'case':expected['case'],'status':status,'body':f,'sha256':hashlib.sha256(raw).hexdigest(),'referenceBody':expected['body'],'matches':status==expected['status'] and normalize(raw)==normalize((E/expected['body']).read_bytes())}
  state['requests'].append(case);out.write_text(json.dumps(state,indent=2)+'\n')
  assert case['matches'],case
 state.update(status='PASS',matchingConditions=len(state['requests']))
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));raise
finally:out.write_text(json.dumps(state,indent=2)+'\n')
print(json.dumps({'status':state['status'],'nativeSha256':n['nativeSha256'],'matchingConditions':state.get('matchingConditions'),'liveReferenceRequests':0}))
