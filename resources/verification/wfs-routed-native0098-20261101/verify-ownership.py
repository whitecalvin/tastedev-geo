from pathlib import Path
import json,sys,base64,urllib.request,urllib.error,xml.etree.ElementTree as ET,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;pg=json.loads((E/'database.json').read_text());cli=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe';cases=[];bodies=E/'ownership-results-bodies';bodies.mkdir(exist_ok=False)
def db(schema):return subprocess.check_output([str(cli),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','life_owner','-d','tastegeo_routed_b_0098_20261101','-c',f'SELECT id,name FROM {schema}.points ORDER BY id'],text=True)
for product,state,role in [('native','native-write-current','administrator'),('reference','reference','ADMIN')]:
 live=json.loads((E/(state+'-live.json')).read_text());base=live['baseUrl'];native=product=='native';schema='native_b' if native else 'reference_b';admin=json.loads((E/state/'auth.json').read_text())['admin'] if native else 'Basic '+base64.b64encode(b'admin:geoserver').decode();second='Basic '+base64.b64encode(b'writer_two:isolated-writer-two-password').decode()
 def call(path,method='GET',body=None,auth=admin):
  q=urllib.request.Request(base+path,data=json.dumps(body).encode() if isinstance(body,dict) else body,method=method,headers={'Authorization':auth,'Content-Type':'application/json' if isinstance(body,dict) else 'application/xml'})
  try:
   with urllib.request.urlopen(q,timeout=25) as v:return v.status,v.read()
  except urllib.error.HTTPError as e:return e.code,e.read()
 status,b=call('/rest/security/usergroup/users' if native else '/rest/security/usergroup/service/default/users','POST',{'user':{'userName':'writer_two','password':'isolated-writer-two-password','enabled':True}});assert status in [200,201],status
 if native:assert call('/rest/security/roles/role/'+role,'POST')[0] in [200,201,409]
 assert call('/rest/security/roles/role/'+role+'/user/writer_two','POST')[0] in [200,201]
 def record(name,response,before=None,change=False):
  status,b=response;(bodies/(product+'-'+name+'.bin')).write_bytes(b);d={'product':product,'case':name,'status':status};token=None
  try:
   root=ET.fromstring(b);token=root.get('lockId');d['wireError']=any(e.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for e in root.iter())
   for e in root.iter():
    if e.tag.split('}')[-1]=='LockId':token=e.text
  except ET.ParseError:d['wireError']=status>=400
  if before is not None:d['changedTargetB']=db(schema)!=before;assert d['changedTargetB']==change,(product,name,d)
  d['pass']=True;cases.append(d);return d,token
 for version in ['1.0.0','1.1.0','2.0.0']:
  ns='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs';fns='http://www.opengis.net/fes/2.0' if version=='2.0.0' else 'http://www.opengis.net/ogc'
  def filt(name):return '<f:Filter>'+('<f:ResourceId rid="'+name+'.1"/>' if version=='2.0.0' else '<f:FeatureId fid="'+name+'.1"/>')+'</f:Filter>'
  def tx(value=None,token=None):
   head=f'<wfs:Transaction xmlns:wfs="{ns}" xmlns:qa="urn:qa" xmlns:f="{fns}" service="WFS" version="{version}" releaseAction="ALL"'+(' lockId="'+token+'"' if token and version=='2.0.0' else '')+'>';field='ValueReference' if version=='2.0.0' else 'Name';content=f'<wfs:Update typeName="qa:points_b"><wfs:Property><wfs:{field}>name</wfs:{field}><wfs:Value>{value}</wfs:Value></wfs:Property>'+filt('points_b')+'</wfs:Update>' if value else '';return (head+('<wfs:LockId>'+token+'</wfs:LockId>' if token and version!='2.0.0' else '')+content+'</wfs:Transaction>').encode()
  before=db(schema);d,_=record(version+'-second-writer-authorized',call('/wfs','POST',tx('second-authorized-'+version),second),before,True);assert d['status']==200 and not d['wireError']
  tag='Query' if version=='2.0.0' else 'Lock';attr='typeNames' if version=='2.0.0' else 'typeName';queries=''.join(f'<wfs:{tag} {attr}="qa:{name}">'+filt(name)+f'</wfs:{tag}>' for name in ['points','points_b']);xml=f'<wfs:LockFeature xmlns:wfs="{ns}" xmlns:qa="urn:qa" xmlns:f="{fns}" service="WFS" version="{version}" expiry="{120 if version=="2.0.0" else 2}">{queries}</wfs:LockFeature>'.encode();d,token=record(version+'-owner-lock-both',call('/wfs','POST',xml));assert d['status']==200 and token
  before=db(schema);d,_=record(version+'-foreign-release',call('/wfs','POST',tx(token=token),second),before,False);assert (d['status']>=400 or d['wireError']) if native else d['status']==200 and not d['wireError']
  before=db(schema);d,_=record(version+'-foreign-write-after-release',call('/wfs','POST',tx('after-foreign-'+version),second),before,not native);assert (d['status']>=400 or d['wireError']) if native else d['status']==200 and not d['wireError']
  if native:
   d,_=record(version+'-owner-release',call('/wfs','POST',tx(token=token)));assert d['status']==200 and not d['wireError']
  before=db(schema);d,_=record(version+'-authorized-write-after-cleanup',call('/wfs','POST',tx('owner-cleanup-'+version),second),before,True);assert d['status']==200 and not d['wireError']
(E/'ownership-results.json').write_text(json.dumps({'cases':cases,'count':len(cases),'pass':True,'intentionalDifference':'Reference allows another authorized writer to release a token; Native preserves owner binding. Both write identities are demonstrated to have target-B write permission.'},indent=2)+'\n');print('Independent DB lock ownership',len(cases),'PASS')
