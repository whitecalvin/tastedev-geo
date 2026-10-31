from pathlib import Path
import json,xml.etree.ElementTree as ET,hashlib,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;Q=R/'resources/verification/wfs-global-levels-qualified-20261031'
def read(p):return json.loads(p.read_text('utf-8'))
def write(n,d):(E/n).write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def selected(result,body=None):
 d={k:v for k,v in result.items() if k not in ['message','functionalPass','expectedDbChange']}
 if 'insertedGeometry' in d:d['insertedGeometry']=sorted(set(d['insertedGeometry']))
 if body and body.exists():
  try:root=ET.fromstring(body.read_bytes())
  except ET.ParseError:return d
  failed=any(n.tag.split('}')[-1]=='FAILED' for n in root.iter())
  if failed:d['failed']=True
 return d
pairs=[]
a=read(E/'reference-legacy.json')['cases'];b=read(E/'native-final-matrix.json')['cases']
for x,y in zip(a,b,strict=True):
 assert x['case']==y['case'];name=x['case'];expected=selected(x['result'],E/'reference-legacy-bodies'/(name+'.bin'));actual=selected(y['result'],E/'native-final-matrix-bodies'/(name+'.bin'));pairs.append({'case':name,'equal':expected==actual,'reference':expected,'native':actual})
write('legacy-selected-comparison.json',{'cases':pairs,'equal':sum(p['equal'] for p in pairs),'different':sum(not p['equal'] for p in pairs),'scope':'Selected root, HTTP status, transaction counts/status, operations, token presence and owned DB changes; messages, full schema and random IDs not equal claims; repeated fixture name geometry rows normalized as sets, independent returned-FID checks in roundtrip10'})
a=read(E/'reference-capabilities.json')['cases'];b=read(E/'native-final-capabilities.json')['cases'];pairs=[{'case':x['case'],'equal':x==y,'reference':x['result'],'native':y['result']} for x,y in zip(a,b,strict=True)];write('capabilities-comparison.json',{'cases':pairs,'equal':sum(p['equal'] for p in pairs),'different':sum(not p['equal'] for p in pairs)})
a=read(Q/'reference-minimum-role.json')['cases'];b=read(E/'native-wfs2-regression.json')['cases'];pairs=[{'case':x['case'],'equal':x==y,'reference':x['result'],'native':y['result']} for x,y in zip(a,b,strict=True)];write('wfs2-selected-comparison.json',{'cases':pairs,'equal':sum(p['equal'] for p in pairs),'different':sum(not p['equal'] for p in pairs),'scope':'Prior minimum-role oracle reused after original canonical hashes verified; selected values only'})
pg=read(E/'database.json');cli=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe';q="SELECT rolsuper,rolcreatedb,rolcreaterole,has_schema_privilege('native','CREATE'),has_schema_privilege('reference','CREATE'),has_table_privilege('native.points','UPDATE'),has_table_privilege('native.policy_tokens','INSERT') FROM pg_roles WHERE rolname=current_user";v=subprocess.check_output([str(cli),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','wfs_app','-d','postgres','-c',q],text=True).strip();assert v=='f|f|f|f|f|t|t';write('minimum-role-proof.json',{'pass':True,'role':'wfs_app','superuser':False,'createDatabase':False,'createRole':False,'schemaCreate':False,'featureDml':True,'lockDml':True,'scope':'Current owned cluster role readback after live cases'})
for n in ['legacy-selected-comparison.json','capabilities-comparison.json','wfs2-selected-comparison.json']:
 d=read(E/n);print(n,d['equal'],d['different']);print([c['case'] for c in d['cases'] if not c['equal']][:12])
