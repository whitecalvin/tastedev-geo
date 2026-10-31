from pathlib import Path
import json,subprocess,urllib.request,urllib.error,base64,uuid,time,hashlib
R=Path.cwd();E=Path(__file__).resolve().parent;pg=json.loads((E/'database.json').read_text());generation=json.loads((E/'private/recovery-generation.json').read_text())['generation'];cli=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe';cases=[];bodies=E/'recovery-final-results-bodies';bodies.mkdir(exist_ok=False)
def sql(db,q):return subprocess.check_output([str(cli),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','wfs_owner','-d',db,'-c',q],text=True).strip()
def data():
 return [sql(db,"SELECT coalesce(json_agg(row_to_json(t)),'[]') FROM (SELECT id,name FROM "+schema+".points ORDER BY id)t") for db,schema in [('postgres','native'),('routed_second','native_b')]]+[sql('postgres',"SELECT coalesce(json_agg(row_to_json(t)),'[]') FROM (SELECT id,name FROM native.points_two ORDER BY id)t")]
def counts():return [int(sql(db,'SELECT count(*) FROM tastegeo_edit.operations')) for db in ['postgres','routed_second']]
def info(state):return json.loads((E/(state+'-live.json')).read_text())['baseUrl'],json.loads((E/state/'auth.json').read_text())
def call(state,path,method='GET',body=None,auth=None,headers=None):
 base,a=info(state);h={'Authorization':auth or a['admin'],'Content-Type':'application/xml'};h.update(headers or {})
 req=urllib.request.Request(base+path,data=body,method=method,headers=h)
 try:
  with urllib.request.urlopen(req,timeout=30) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
def write_case(name,response,before,expected_status):
 status,b=response;changed=data()!=before;assert status in expected_status,(name,status,b[:200]);(bodies/(name+'.bin')).write_bytes(b);cases.append({'case':name,'status':status,'dataChanged':changed,'receiptCounts':counts(),'pass':True});(E/'recovery-final-progress.json').write_text(json.dumps({'cases':cases},indent=2)+'\n');return b
head='<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:qa="urn:qa" service="WFS" version="2.0.0">'
def tx(content):return (head+content+'</wfs:Transaction>').encode()
def ins(name,value):return '<wfs:Insert><qa:'+name+'><qa:name>'+value+'</qa:name></qa:'+name+'></wfs:Insert>'
owner='a'*64;digest='b'*64
headers={'x-tastegeo-edit-owner':owner,'x-tastegeo-edit-digest':digest,'x-tastegeo-edit-generation':generation}
def edit(state,key,body,mode='execute',auth=None):return call(state,'/rest/feature-edit-operations/'+key,'POST',body,auth,{**headers,'x-tastegeo-edit-mode':mode})
state='native-primary-recovery-r2'
original=json.loads((E/'private/original-recovery-receipt.json').read_text());original_body=tx(ins('points','receipt-primary-unique'));before=data();c=counts();write_case('preserved-original-key-after-fix',edit(state,original['key'],original_body,'lookup'),before,[200]);assert data()==before and counts()==c
stored=json.loads(sql('postgres',"SELECT row_to_json(t) FROM (SELECT key,scope,digest,result FROM tastegeo_edit.operations WHERE key='"+original['key']+"')t"));assert stored==original
key=str(uuid.uuid4());body=tx(ins('points','receipt-primary-unique-r2'));before=data();old=counts();result=write_case('unique-backend-execute',edit(state,key,body),before,[200]);assert data()!=before and counts()==[old[0]+1,old[1]]
for mode in ['execute','lookup']:
 before=data();again=write_case('same-key-'+mode,edit(state,key,body,mode),before,[200]);assert again==result and data()==before and counts()==[old[0]+1,old[1]]
# An authorized second writer must not read the first account's existing result.
_,a=info(state)
for path,method,obj in [('/rest/security/usergroup/users','POST',{'user':{'userName':'writer_two','password':'isolated-writer-two-password','enabled':True}}),('/rest/security/roles/role/administrator','POST',None),('/rest/security/roles/role/administrator/user/writer_two','POST',None)]:
 h={'Content-Type':'application/json'};status,b=call(state,path,method,json.dumps(obj).encode() if obj else None,headers=h);assert status in ([200,201,409] if path=='/rest/security/roles/role/administrator' else [200,201]),(path,status)
second='Basic '+base64.b64encode(b'writer_two:isolated-writer-two-password').decode();before=data();write_case('foreign-account-owned-key-hidden',edit(state,key,body,'lookup',second),before,[404]);assert data()==before
before=data();write_case('reader-write-denied',edit(state,str(uuid.uuid4()),body,auth=a['reader']),before,[401,403]);assert data()==before
# Rollback must not reserve the key or publish a successful receipt.
failed_key=str(uuid.uuid4());atomic_body=tx(ins('points','receipt-atomic-a')+ins('points_two','reserved'));before=data();count_before=counts();write_case('same-backend-failed-data-and-result-rollback',edit(state,failed_key,atomic_body),before,[400,500]);assert data()==before and counts()==count_before
sql('postgres',"UPDATE native.points_two SET name='reserved-moved-for-retry' WHERE id=1")
before=data();atomic_result=write_case('original-key-reused-after-obstacle-fixed',edit(state,failed_key,atomic_body),before,[200]);assert data()!=before and counts()==[count_before[0]+1,count_before[1]]
before=data();assert write_case('original-key-does-not-duplicate-after-success',edit(state,failed_key,atomic_body),before,[200])==atomic_result;assert data()==before
# Drop the response body after headers, then recover using the same key.
lost_key=str(uuid.uuid4());lost_body=tx(ins('points','receipt-response-lost'));base,a=info(state);request=urllib.request.Request(base+'/rest/feature-edit-operations/'+lost_key,data=lost_body,headers={'Authorization':a['admin'],'Content-Type':'application/xml',**headers,'x-tastegeo-edit-mode':'execute'},method='POST')
with urllib.request.urlopen(request,timeout=30) as v:assert v.status==200
before=data();lost_result=write_case('lost-response-result-lookup',edit(state,lost_key,lost_body,'lookup'),before,[200]);assert data()==before
marker=E/state/'restarted.json';previous=marker.read_bytes() if marker.exists() else None;(E/state/'restart').touch()
for _ in range(100):
 try:
  if marker.exists() and marker.read_bytes()!=previous and call(state,'/health/ready')[0]==200:break
 except (OSError,TimeoutError):pass
 time.sleep(.2)
else:raise RuntimeError('Owned recovery server restart timeout')
before=data();assert write_case('restart-same-key-original-result',edit(state,lost_key,lost_body),before,[200])==lost_result;assert data()==before
# Existing receipt keys must not be silently partitioned into several databases.
state='native-multi-recovery-r2'
for mode in ['execute','lookup','generation']:
 for name in ['points','points_b']:
  before=data();c=counts();r=edit(state,str(uuid.uuid4()),tx(ins(name,'must-not-partition-key-'+mode)),mode);status=r[0];write_case('multi-backend-'+mode+'-'+name,r,before,[400] if mode=='execute' else [503]);assert data()==before and counts()==c
before=data();c=counts();write_case('multi-backend-existing-owned-result-unavailable',edit(state,key,body,'lookup'),before,[503]);assert data()==before and counts()==c
(E/'recovery-final-results.json').write_text(json.dumps({'cases':cases,'pass':True,'count':len(cases),'scope':'Single writable backend mixed with read-only samples: atomic data/receipt, original keys, response loss, restart, owner isolation. Multiple independent write profiles reject recoverable operations; full distributed recovery/restore-set protocol not implemented.'},indent=2)+'\n');print('Recovery safety',len(cases),'PASS')
