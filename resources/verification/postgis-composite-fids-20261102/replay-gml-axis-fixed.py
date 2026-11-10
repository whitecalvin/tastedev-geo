"""Replay the changed Native producer against hash-verified frozen reference responses."""
from pathlib import Path
from decimal import Decimal
import hashlib, json, os, subprocess, urllib.request, urllib.error, urllib.parse
import xml.etree.ElementTree as ET

R=Path.cwd(); E=Path(__file__).resolve().parent
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
n=json.loads((E/'native-live.json').read_text()); artifact=json.loads((E/'artifact.json').read_text())
assert n['nativeSha256']==artifact['sha256']==sha(R/artifact['path'])
assert n['baseUrl'].startswith('http://127.0.0.1:')
binding=json.loads((E/'reference-binding.json').read_text())
reference_root=R/'resources/verification/reference3-runtime-20261030'
assert binding['sourceCommit']=='43aad8a81dec0d5376ad58f7929b3cac60a7dbbb'
for name,digest in binding['libraries'].items():assert sha(reference_root/'runtime'/name)==digest
for name,digest in binding['launcherInputs'].items():assert sha(Path(name))==digest
assert sha(reference_root/'launcher/ReferenceServer.class')==binding['launcherClassSha256']

assert n['nativeSha256']!='c7fe1b3820a6e42fbba4a1dbdf846e33b69a3f30e1bb5c1370fa3984204d7a24'
a=json.loads((E/'private/native/auth.json').read_text()); d=json.loads((E/'private/environment.json').read_text())
headers={'Authorization':'Bearer '+a['admin'],'Content-Type':'application/xml'}
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=[str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
def snapshot(table):return hashlib.sha256(sql(f'SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.{table} t').encode()).hexdigest()
baselines={'assets':'74cfb8771f91d1c4fb69035531f39d0230873647d6aa8f3ccba51c85fa14bf00','uuid_assets':'c7489f2155f4faebeadd2fcc06d60fd814e119220dce5bae874e140528473604','numeric_assets':'63edc5efeb975244db6f3bd2d5e140f31ae3895b8b866aa19fc1706299936d12','literal_assets':json.loads((E/'literal-edit-fixture.json').read_text())['originalTableSha256']}
baselines['single_baseline']=json.loads((E/'core-profile-final-data-20261105.json').read_text())['singleBaselineSha256']
assert all(snapshot(t)==h for t,h in baselines.items())
empty_tables=['generated_assets','derived_assets','literal_default_assets']
assert all(sql(f'SELECT count(*) FROM composite.{table}')=='0' for table in empty_tables)
prefix='gml-fixed-'+n['nativeSha256'][:8];target=E/(prefix+'.json');assert not target.exists()
state={'status':'RUNNING','nativeSha256':n['nativeSha256'],'source':artifact['source'],'referenceBindingSha256':sha(E/'reference-binding.json'),'reusedReference':[],'requests':[],'cases':[],'baselines':baselines,'scope':'Same request FID/properties/geometry, CRS metadata and numeric ordinates; mutation accepted/rejected and exact stored point. Not lexical exception parity or all geometry types.'}
def save():target.write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def document(name):
 p=E/name;doc=json.loads(p.read_text());ref=doc.get('reference',{})
 assert ref.get('runtimeRevision')==binding['runtimeRevision'][:8] and ref.get('source')=='3.1.0-SNAPSHOT/43aad8a',name
 state['reusedReference'].append({'record':name,'sha256':sha(p),'sameDatabaseBaselinesVerified':True})
 for q in doc['requests']:
  assert sha(E/q['body'])==q['sha256'],q['body']
 return doc
def call(path,body=None):
 try:
  with urllib.request.urlopen(urllib.request.Request(n['baseUrl']+path,data=body.encode() if body else None,headers=headers),timeout=40) as response:status,raw=response.status,response.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 name=prefix+'-'+str(len(state['requests']))+'.bin';assert not(E/name).exists();(E/name).write_bytes(raw)
 state['requests'].append({'path':path,'requestXml':body,'status':status,'body':name,'sha256':hashlib.sha256(raw).hexdigest()});save()
 return status,raw
local=lambda tag:tag.split('}')[-1]
def point(raw):
 root=ET.fromstring(raw);g=next((e for e in root.iter() if local(e.tag)=='Point'),None)
 if g is None:return None
 pos=next((e.text for e in g if local(e.tag) in ['pos','coordinates']),None)
 return {'srsName':g.attrib.get('srsName'),'coordinates':[str(Decimal(v).normalize()) for v in pos.replace(',',' ').split()]}
def rows(raw,table):
 root=ET.fromstring(raw);result=[]
 def expanded(e):return (e.tag,dict(sorted(e.attrib.items())),(e.text or '').strip(),[expanded(c) for c in e])
 for f in root.iter():
  if local(f.tag)!=table:continue
  fid=next((v for k,v in f.attrib.items() if k=='fid' or local(k)=='id'),None);assert fid
  result.append((fid,[expanded(c) for c in f if local(c.tag)!='boundedBy']))
 return sorted(result)
try:
 for record,kind in [('composite-gml-c7fe1b38.json','full'),('gml-axis-c7fe1b38.json','point'),('gml-emitted-uri-c7fe1b38.json','point'),('wfs-bbox-axis-c7fe1b38.json','json'),('gml-legacy-uri-context-reference-20261106.json','auto')]:
  doc=document(record)
  for q in doc['requests']:
   if q.get('product','reference')!='reference':continue
   status,raw=call(q['path']);expected=(E/q['body']).read_bytes();params=urllib.parse.parse_qs(urllib.parse.urlsplit(q['path']).query)
   form=kind if kind!='auto' else ('json' if params.get('OUTPUTFORMAT')==['application/json'] else 'point')
   if form=='full':
    table=(params.get('TYPENAMES') or params['TYPENAME'])[0].split(':')[-1];actual,wanted=rows(raw,table),rows(expected,table)
   elif form=='point':actual,wanted=point(raw),point(expected)
   else:
    ajson,bjson=json.loads(raw),json.loads(expected)
    normalize=lambda j:sorted((f['id'],f['properties'],f['geometry']) for f in j['features'])
    actual,wanted=normalize(ajson),normalize(bjson)
   equal=status==q.get('status',200) and actual==wanted
   state['cases'].append({'referenceRecord':record,'path':q['path'],'equal':equal,'actual':actual,'expected':wanted});save()
 doc=document('legacy-axis-input-c7fe1b38.json')
 requests=[q for q in doc['requests'] if q['product']=='reference']
 assert len(requests)==len(doc['cases'])*2
 cleanup=requests[1]['requestXml']
 for i,case in enumerate(doc['cases']):
  try:
   status,raw=call('/ows',requests[i*2]['requestXml']);accepted=not any(local(e.tag) in ['Exception','ServiceException','FAILED'] for e in ET.fromstring(raw).iter())
   stored=sql("SELECT ST_AsText(geom) FROM composite.literal_assets WHERE tenant='a,b' AND part=7")
   wanted=case['reference'];equal=accepted==wanted['accepted'] and stored==wanted['storedPoint']
   state['cases'].append({'referenceRecord':'legacy-axis-input-c7fe1b38.json','version':case['version'],'srsName':case['srsName'],'wirePosition':case['wirePosition'],'equal':equal,'statusEqual':status==wanted['status'],'actual':{'status':status,'accepted':accepted,'storedPoint':stored},'expected':wanted});save()
  finally:
   status,raw=call('/ows',cleanup);assert status==200 and not any(local(e.tag) in ['Exception','ServiceException','FAILED'] for e in ET.fromstring(raw).iter());assert snapshot('literal_assets')==baselines['literal_assets']
 state['finalBaselines']={t:snapshot(t) for t in baselines};assert state['finalBaselines']==baselines
 state['finalEmptyRows']={table:int(sql(f'SELECT count(*) FROM composite.{table}')) for table in empty_tables};assert not any(state['finalEmptyRows'].values())
 state['httpStatusDifferences']=sum(c.get('statusEqual') is False for c in state['cases']);state['differences']=sum(not c['equal'] for c in state['cases']);state['status']='PASS' if state['differences']==0 and state['httpStatusDifferences']==0 else 'DIFFERENCES_REQUIRING_REVIEW';save()
 print(json.dumps({'status':state['status'],'conditions':len(state['cases']),'differences':state['differences'],'httpStatusDifferences':state['httpStatusDifferences'],'referenceRequestsReexecuted':0}))
except Exception as ex:
 state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));save();raise
