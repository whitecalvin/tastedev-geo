from pathlib import Path
import sys,json,base64,urllib.request,urllib.error,xml.etree.ElementTree as ET,subprocess,hashlib,time
R=Path.cwd();E=Path(__file__).resolve().parent;base=sys.argv[1];label=sys.argv[2];native=label.startswith('native');admin=sys.argv[3] if len(sys.argv)>3 else 'Basic '+base64.b64encode(b'admin:geoserver').decode();reader=sys.argv[4] if len(sys.argv)>4 else 'Basic '+base64.b64encode(b'reader:isolated-reader-only').decode();pg=json.loads((E/'database.json').read_text());schema='native' if native else 'reference';cli=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe';cases=[];bodies=E/(label+'-bodies');bodies.mkdir(exist_ok=False)
targets={'points':('tastegeo_routed_0098_20261101',schema,'points'),'points_two':('tastegeo_routed_0098_20261101',schema,'points_two'),'points_b':('tastegeo_routed_b_0098_20261101',schema+'_b','points'),'points_ro':('tastegeo_routed_0098_20261101',schema+'_ro','points')}
def sql(database,query):return subprocess.check_output([str(cli),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','life_owner','-d',database,'-c',query],text=True).strip()
def snapshot():
 groups={}
 for db in ['tastegeo_routed_0098_20261101','tastegeo_routed_b_0098_20261101']:
  parts=[]
  for name,(database,sc,table) in targets.items():
   if db==database:parts.extend(["'"+name+"'",f"(SELECT coalesce(json_agg(row_to_json(t)),'[]') FROM (SELECT id,name,ST_AsText(geom) geom FROM {sc}.{table} ORDER BY id)t)"])
  groups.update(json.loads(sql(db,'SELECT json_build_object('+','.join(parts)+')')))
 return groups
def call(path,method='GET',body=None,auth=admin):
 h={'Content-Type':'application/json' if isinstance(body,dict) else 'application/xml'}
 if auth:h['Authorization']=auth
 q=urllib.request.Request(base+path,data=json.dumps(body).encode() if isinstance(body,dict) else body,headers=h,method=method)
 try:
  with urllib.request.urlopen(q,timeout=30) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
def record(name,response,before=None,expected=None):
 status,b=response;(bodies/(name+'.bin')).write_bytes(b);d={'status':status};token=None
 try:
  root=ET.fromstring(b);d['root']=root.tag;token=root.get('lockId');ops=[]
  for n in root.iter():
   tag=n.tag.split('}')[-1]
   if tag=='LockId':token=n.text
   if tag in ['Exception','ServiceException']:d['error']=n.get('exceptionCode') or n.get('code')
   if tag in ['SUCCESS','FAILED']:d['transactionStatus']=tag
   if tag in ['totalInserted','totalUpdated','totalDeleted']:d[tag]=int(n.text)
   op=n.get('name') if tag=='Operation' else tag
   if op in ['Transaction','LockFeature','GetFeatureWithLock']:ops.append(op)
  if 'caps' in name:d['operations']=sorted(set(ops))
 except (ET.ParseError,ValueError):pass
 if before is not None:
  after=snapshot();d['changedTargets']=sorted(k for k in before if before[k]!=after[k]);d['expectedTargets']=sorted(expected);d['functionalPass']=d['changedTargets']==d['expectedTargets'];d['beforeSha256']=hashlib.sha256(json.dumps(before,sort_keys=True).encode()).hexdigest();d['afterSha256']=hashlib.sha256(json.dumps(after,sort_keys=True).encode()).hexdigest()
 if before is not None:
  denied=not expected and '-release-only-' not in name
  wire_failure=status>=400 or 'error' in d or d.get('transactionStatus')=='FAILED'
  d['wireOutcomeMatchesExpected']=wire_failure if denied else status==200 and not wire_failure
  d['functionalPass']=d['functionalPass'] and d['wireOutcomeMatchesExpected']
 cases.append({'case':name,'result':d});(E/(label+'-progress.json')).write_text(json.dumps({'cases':cases},indent=2)+'\n');return d,token
assert call('/rest/services/wfs/settings.json','PUT',{'wfs':{'serviceLevel':'COMPLETE'}})[0]==200
for version in (['2.0.0'] if '--baseline' in sys.argv else ['1.0.0','1.1.0','2.0.0']):
 ns='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs';fes='http://www.opengis.net/fes/2.0' if version=='2.0.0' else 'http://www.opengis.net/ogc';head=f'<wfs:Transaction xmlns:wfs="{ns}" xmlns:qa="urn:qa" xmlns:f="{fes}" service="WFS" version="{version}"'
 def tx(content='',token=None,release='ALL'):return (head+f' releaseAction="{release}"'+(' lockId="'+token+'"' if token and version=='2.0.0' else '')+'>'+('<wfs:LockId>'+token+'</wfs:LockId>' if token and version!='2.0.0' else '')+content+'</wfs:Transaction>').encode()
 def filt(name):return '<f:Filter>'+('<f:ResourceId rid="'+name+'.1"/>' if version=='2.0.0' else '<f:FeatureId fid="'+name+'.1"/>')+'</f:Filter>'
 def insert(name,marker):
  if marker!='reserved':marker+='-current'
  return f'<wfs:Insert><qa:{name}><qa:name>{marker}</qa:name></qa:{name}></wfs:Insert>'
 def update(name,marker):return f'<wfs:Update typeName="qa:{name}"><wfs:Property><wfs:'+('ValueReference' if version=='2.0.0' else 'Name')+f'>name</wfs:'+('ValueReference' if version=='2.0.0' else 'Name')+f'><wfs:Value>{marker}</wfs:Value></wfs:Property>'+filt(name)+'</wfs:Update>'
 def delete(name):return f'<wfs:Delete typeName="qa:{name}">'+filt(name)+'</wfs:Delete>'
 record(version+'-caps',call('/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION='+version))
 if '--baseline' in sys.argv:
  before=snapshot();record(version+'-mixed-before-insert',call('/wfs','POST',tx(insert('points','baseline-must-not-run'))),before,[]);continue
 if '--locks-only' not in sys.argv:
  for name in targets:
   for actor,auth in [('admin',admin),('reader',reader),('anonymous',None)]:
    for operation in ['insert','update','delete']:
     case=version+'-'+name+'-'+operation+'-'+actor;content={'insert':insert(name,case),'update':update(name,case),'delete':delete(name)}[operation];before=snapshot();expected=[name] if actor=='admin' and name!='points_ro' else [];d,_=record(case,call('/wfs','POST',tx(content),auth),before,expected)
     if operation=='delete' and name in d['changedTargets']:
      db,sc,table=targets[name];sql(db,f"INSERT INTO {sc}.{table} VALUES(1,'reserved',ST_SetSRID(ST_Point(127,37),4326))")
  for case,content,expected in [
   ('same-backend-two-stores',insert('points','same-a-'+version)+insert('points_two','same-c-'+version),['points','points_two']),
   ('same-backend-rollback',insert('points','rollback-a-'+version)+insert('points_two','reserved'),[]),
   ('independent-backends',insert('points','distributed-a-'+version)+insert('points_b','distributed-b-'+version),[] if native else ['points','points_b']),
   ('independent-failure',insert('points','distributed-failed-'+version)+insert('points_b','reserved'),[]),
   ('readonly-mixed',insert('points','readonly-failed-'+version)+insert('points_ro','must-not-write'),[])]:
   before=snapshot();d,_=record(version+'-'+case,call('/wfs','POST',tx(content)),before,expected)
   if case.startswith('independent'):d['safetyBoundary']='Native rejects multiple independent atomic backends before mutation; reference result retained separately'
 for op in ['LockFeature','GetFeatureWithLock']:
  for selected in [['points'],['points_b'],['points','points_b']]:
   suffix=op+'-'+ '+'.join(selected);tag='Query' if op=='GetFeatureWithLock' or version=='2.0.0' else 'Lock';attr='typeNames' if version=='2.0.0' else 'typeName';queries=''.join(f'<wfs:{tag} {attr}="qa:{name}">'+filt(name)+f'</wfs:{tag}>' for name in selected);xml=f'<wfs:{op} xmlns:wfs="{ns}" xmlns:qa="urn:qa" xmlns:f="{fes}" service="WFS" version="{version}" expiry="{120 if version=='2.0.0' else 2}">{queries}</wfs:{op}>'.encode();d,token=record(version+'-lock-'+suffix,call('/wfs','POST',xml));d['tokenPresent']=bool(token);d['functionalPass']=d['status']==200 and bool(token) and 'error' not in d
   if token:
    before=snapshot();record(version+'-held-tokenless-'+suffix,call('/wfs','POST',tx(update(selected[0],'must-stay-blocked'))),before,[])
    before=snapshot();d,_=record(version+'-release-only-'+suffix,call('/wfs','POST',tx(token=token)),before,[]);d['functionalPass']=d['functionalPass'] and not d.get('error') and d.get('transactionStatus')!='FAILED'
    before=snapshot();record(version+'-released-write-'+suffix,call('/wfs','POST',tx(update(selected[-1],'after-release-'+version+'-'+suffix))),before,[selected[-1]])
(E/(label+'.json')).write_text(json.dumps({'cases':cases,'count':len(cases),'pass':all(c['result'].get('functionalPass',True) for c in cases),'failures':[c['case'] for c in cases if c['result'].get('functionalPass') is False],'scope':'Actual per-store DB state deltas; reference independent-store writes measured, Native cross-backend atomicity deliberately fail-closed'},indent=2)+'\n');print(json.dumps({'count':len(cases),'failures':[c['case'] for c in cases if c['result'].get('functionalPass') is False]}))
