"""Owned loopback-only, two-database acceptance for the existing D finding."""
from pathlib import Path
import sys,base64,concurrent.futures,hashlib,json,os,secrets,shutil,socket,subprocess,time,urllib.request,urllib.error,uuid
E=Path(__file__).resolve().parent;R=E.parents[2];S=R/'target/release-gate/confirmed-three-runtime-20261111';B=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
assert not S.exists();(S/'data').mkdir(parents=True);(S/'tmp').mkdir()
artifact=json.loads((E/'native-current.json').read_text());N=R/artifact['path'];assert N.is_file() and hashlib.sha256(N.read_bytes()).hexdigest()==artifact['sha256']
sha=lambda b:hashlib.sha256(b).hexdigest()
report={'finding':'D-MULTI-BACKEND-EDIT-RECOVERY','status':'IN_PROGRESS','nativeSha256':sha(N.read_bytes()),'requests':[],'checks':[],'operatingDataTouched':False}
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};env.update(TEMP=str(S/'tmp'),TMP=str(S/'tmp'),TMPDIR=str(S/'tmp'))
handles=[];child=None;pgstarted=False
port=lambda:None
def freeport():
 with socket.socket() as sock:sock.bind(('127.0.0.1',0));return sock.getsockname()[1]
pport=freeport();nport=freeport();base='http://127.0.0.1:'+str(nport);admin=secrets.token_hex(32);reader=secrets.token_hex(32);generation=str(uuid.uuid4());anchors={};generations={}
def cmd(args,body=None):
 if Path(args[0]).name=='pg_ctl.exe':
  with (E/'multi-pg-control.log').open('ab') as log:
   result=subprocess.run([str(a) for a in args],input=body,env=env,stdout=log,stderr=subprocess.STDOUT,timeout=120,creationflags=subprocess.CREATE_NO_WINDOW)
  if result.returncode:raise RuntimeError('owned pg_ctl failed')
  return b''
 result=subprocess.run([str(a) for a in args],input=body,env=env,capture_output=True,timeout=120,creationflags=subprocess.CREATE_NO_WINDOW)
 if result.returncode:raise RuntimeError('owned command failed: '+str(args[0])+' '+result.stderr.decode('utf8','replace')[:150])
 return result.stdout
def sql(db,text):return cmd([B/'psql.exe','-X','-A','-t','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',pport,'-U','multi_owner','-d',db],text.encode()).decode('utf8').strip()
def stop():
 global child
 if child is not None and child.poll() is None:
  child.terminate()
  try:child.wait(15)
  except subprocess.TimeoutExpired:child.kill();child.wait(10)
 child=None
 for h in handles:h.close()
 handles.clear()
def start():
 global child
 env.update(TASTEGEO_EDIT_RECOVERY_GENERATIONS=json.dumps(generations),TASTEGEO_EDIT_RECOVERY_SET_SHA256_BY_TARGET=json.dumps(anchors)) if generations else None
 log=(E/('multi-runtime-'+str(len(report['checks']))+'.log')).open('wb');handles.append(log)
 child=subprocess.Popen([str(N)],cwd=S,env=env,stdout=log,stderr=subprocess.STDOUT,stdin=subprocess.DEVNULL,creationflags=subprocess.CREATE_NO_WINDOW)
 for _ in range(300):
  assert child.poll() is None,'Owned Native exited'
  try:
   with urllib.request.urlopen(base+'/health/ready',timeout=1) as response:
    if response.status==200:return
  except OSError:pass
  time.sleep(.2)
 raise RuntimeError('readiness deadline')
def body(target,value='saved'):
 return ('<wfs:Transaction service="WFS" version="2.0.0" xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:qa="urn:qa"><wfs:Insert><qa:'+target+'><qa:label>'+value+'</qa:label><qa:geom><gml:Point srsName="CRS:84"><gml:pos>127 37</gml:pos></gml:Point></qa:geom></qa:'+target+'></wfs:Insert></wfs:Transaction>').encode()
def call(target,key,mode='execute',namespace=None,owner='1'*64,value='saved',role='admin',gen=None,extra=None):
 path='/rest/feature-edit-operations/'+(('v2.'+namespace+'.') if namespace else '')+key
 headers={'Content-Type':'application/xml','x-tastegeo-edit-owner':owner,'x-tastegeo-edit-digest':'2'*64,'x-tastegeo-edit-mode':mode,'x-tastegeo-edit-generation':gen or generation,**(extra or {})}
 if role!='anonymous':headers['Authorization']='Bearer '+(admin if role=='admin' else reader)
 req=urllib.request.Request(base+path,data=body(target,value),headers=headers)
 try:
  with urllib.request.urlopen(req,timeout=40) as res:code,data=res.status,res.read()
 except urllib.error.HTTPError as error:code,data=error.code,error.read()
 assert admin.encode() not in data and reader.encode() not in data
 report['requests'].append({'target':target,'key':key,'namespace':namespace,'mode':mode,'owner':owner,'role':role,'status':code,'body':data.decode('utf8','replace')})
 return code,data
def success(result):return result[0]==200 and b'Exception' not in result[1] and b':FAILED' not in result[1]
def check(name,condition):
 assert condition,name
 report['checks'].append(name)
def control(target,namespace,action='status',revision='',**fields):
 extra={'x-tastegeo-recovery-action':action,'x-tastegeo-recovery-revision':revision,**fields}
 code,data=call(target,str(uuid.uuid4()),'recovery',namespace,extra=extra)
 assert code==200,(action,code,data[:250])
 return json.loads(data)
def fault_workflow(generation):
 global pgstarted
 def send(*args,**kwargs):
  kwargs.setdefault('gen',generation if args[0]=='a' else generations.get(namespaces['b'],generation))
  return call(*args,**kwargs)
 ns=namespaces['a'];key=str(uuid.uuid4());assert success(send('a',key,namespace=ns,value='outage-original'))
 sql('multi_a',"CREATE FUNCTION public.pause_owned_insert() RETURNS trigger LANGUAGE plpgsql AS $$BEGIN IF NEW.label='crash' THEN PERFORM pg_sleep(8);END IF;RETURN NEW;END$$;CREATE TRIGGER pause_owned AFTER INSERT ON public.points FOR EACH ROW EXECUTE FUNCTION public.pause_owned_insert();")
 pending=str(uuid.uuid4());before=sql('multi_a','SELECT count(*) FROM public.points')
 def crashing_send():
  try:return send('a',pending,namespace=ns,value='crash')
  except OSError:return None
 with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
  future=pool.submit(crashing_send)
  for _ in range(50):
   if sql('postgres',"SELECT count(*) FROM pg_stat_activity WHERE datname='multi_a' AND usename='multi_app' AND wait_event='PgSleep'")=='1':break
   time.sleep(.1)
  else:raise RuntimeError('owned insert never reached the pre-commit trigger')
  child.kill();child.wait(15);stop();future.result(timeout=15)
 for _ in range(100):
  if sql('postgres',"SELECT count(*) FROM pg_stat_activity WHERE datname='multi_a' AND usename='multi_app'")=='0':break
  time.sleep(.1)
 check('process kill rolls back data and result',sql('multi_a','SELECT count(*) FROM public.points')==before and sql('multi_a',"SELECT count(*) FROM tastegeo_edit.operations WHERE key='"+pending+"'")=='0')
 sql('multi_a','DROP TRIGGER pause_owned ON public.points;DROP FUNCTION public.pause_owned_insert();')
 start();check('process kill original-key retry',success(send('a',pending,namespace=ns,value='crash')) and sql('multi_a',"SELECT count(*) FROM public.points WHERE label='crash'")=='1')
 sql('postgres',"ALTER DATABASE multi_a ALLOW_CONNECTIONS false;SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname='multi_a' AND usename='multi_app';")
 check('A outage does not report completion',not success(send('a',key,'lookup',ns,value='outage-original')))
 check('A outage leaves B writable',success(send('b',str(uuid.uuid4()),namespace=namespaces['b'])))
 sql('postgres','ALTER DATABASE multi_a ALLOW_CONNECTIONS true;')
 check('A connection recovery reuses result',success(send('a',key,namespace=ns,value='outage-original')) and sql('multi_a',"SELECT count(*) FROM public.points WHERE label='outage-original'")=='1')
 cmd([B/'pg_ctl.exe','-D',S/'postgres','-m','fast','-w','stop']);pgstarted=False
 check('physical DB stop does not report completion',not success(send('a',key,'lookup',ns,value='outage-original')))
 cmd([B/'pg_ctl.exe','-D',S/'postgres','-o','-p '+str(pport)+' -h 127.0.0.1','-l',E/'multi-postgres.log','-w','start']);pgstarted=True
 check('physical DB restart with live Native recovers',success(send('a',key,namespace=ns,value='outage-original')))
 report['status']='NATIVE_ACCEPTED';report['remaining']=['Admin route workflow validation']

try:
 cmd([B/'initdb.exe','-D',S/'postgres','-U','multi_owner','-A','trust','--encoding=UTF8','--locale=C'])
 cmd([B/'pg_ctl.exe','-D',S/'postgres','-o','-p '+str(pport)+' -h 127.0.0.1','-l',E/'multi-postgres.log','-w','start']);pgstarted=True
 sql('postgres','CREATE ROLE multi_app LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS;')
 for name in ['multi_a','multi_b']:sql('postgres','CREATE DATABASE '+name+';')
 catalog={k:{} for k in ['workspaces','namespaces','stores','resources','styles','layers','layer_groups']};catalog['default_workspace']='qa';catalog['workspaces']['qa']={'name':'qa'};catalog['namespaces']['qa']={'prefix':'qa','uri':'urn:qa','workspace':'qa'}
 for suffix in ['a','b']:
  db='multi_'+suffix;target='qa:'+suffix;var='TASTEGEO_MULTI_'+suffix.upper()
  env[var]='host=127.0.0.1 port='+str(pport)+' dbname='+db+' user=multi_app sslmode=disable'
  sql(db,'CREATE EXTENSION postgis;CREATE TABLE public.points(id bigserial PRIMARY KEY,label text NOT NULL,geom geometry(Point,4326));')
  G=R/'resources/guides/recovery-set-20261017'
  for script in ['receipt-schema.sql','recovery-schema.sql','maintenance-schema.sql','consistency-schema.sql']:sql(db,(G/script).read_text())
  sql(db,"ALTER TABLE tastegeo_edit.recovery ADD COLUMN recovery_set text,ADD COLUMN restore_confirmed boolean NOT NULL DEFAULT false;INSERT INTO tastegeo_edit.recovery(singleton,generation,phase) VALUES(true,'"+generation+"','normal');INSERT INTO tastegeo_edit.recovery_targets VALUES('public','points');GRANT USAGE ON SCHEMA public,tastegeo_edit TO multi_app;GRANT SELECT,INSERT,UPDATE,DELETE ON public.points TO multi_app;GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA public TO multi_app;GRANT SELECT,INSERT ON tastegeo_edit.operations,tastegeo_edit.recovery_events TO multi_app;GRANT SELECT,UPDATE ON tastegeo_edit.recovery TO multi_app;GRANT SELECT ON tastegeo_edit.recovery_spec,tastegeo_edit.recovery_targets TO multi_app;GRANT EXECUTE ON FUNCTION tastegeo_edit.lock_recovery_targets() TO multi_app;")
  catalog['stores'][target]={'name':target,'workspace':'qa','endpoint':{'kind':'database','connection':'env:'+var},'kind':'vector','native_schema':'public','expose_primary_keys':False}
  catalog['resources'][target]={'name':target,'store':target,'native_crs':'EPSG:4326','kind':'feature','native_name':'points'};catalog['layers'][target]={'name':target,'resource':target,'default_style':None,'queryable':True}
 (S/'state.json').write_text(json.dumps({'schema_version':1,'catalog':catalog,'wms':None,'wfs':None,'wmts':None,'wcs':None}))
 env.update(GEOSERVER_DATA_DIR=str(S/'data'),GEOSERVER_RS_STATE_PATH=str(S/'state.json'),GEOSERVER_RS_LISTEN_ADDRESS='127.0.0.1:'+str(nport),GEOSERVER_RS_ONLINE_RESOURCE=base+'/ows',GEOSERVER_RS_ADMIN_BEARER_TOKEN=admin,GEOSERVER_RS_BEARER_TOKEN=reader,GEOSERVER_RS_WATCH_DATA_DIR='false',TASTEGEO_EDIT_RECOVERY_GENERATION=generation)
 start();namespaces={}
 for suffix in ['a','b']:
  code,data=call(suffix,str(uuid.uuid4()),'generation');check('generation '+suffix,code==200)
  namespaces[suffix]=json.loads(data)['targetNamespace'];generations[namespaces[suffix]]=generation
 if '--resume-faults' in sys.argv:
  previous=json.loads((E/'multi-attempt6/multi-backend-http-result.json').read_text());assert previous['nativeSha256']==report['nativeSha256'] and previous['ownedProcessesStopped'] and "crashing_call" in previous['error']
  report['reused']={'receipt':'multi-attempt6/multi-backend-http-result.json','sha256':sha((E/'multi-attempt6/multi-backend-http-result.json').read_bytes()),'checks':previous['checks'],'reason':'Current Native target, restore and response-loss checks passed; resume only the fault workflow after correcting a driver callback name.'}
  fault_workflow(generation)
 else:
  if '--resume-restoration' in sys.argv:
   previous=json.loads((E/'multi-attempt2/multi-backend-http-result.json').read_text())
   assert previous['nativeSha256']==report['nativeSha256'] and previous['ownedProcessesStopped'] and len(previous['checks'])==15
   report['reused']={'receipt':'multi-attempt2/multi-backend-http-result.json','sha256':sha((E/'multi-attempt2/multi-backend-http-result.json').read_bytes()),'checks':previous['checks']}
   key=str(uuid.uuid4());ns=namespaces['a']
   assert success(call('a',key,namespace=ns)) and success(call('b',key,namespace=namespaces['b']))
   b=control('b',namespaces['b']);a=control('a',ns);a=control('a',ns,'begin',a['revision']);a=control('a',ns,'capture',a['revision'])
   check('selected catalog coverage',a['check']=='CAPTURED_KEEP_EXTERNALLY' and len(a['manifest']['catalog']['layers'])==1)
  else:
   check('independent namespaces',namespaces['a']!=namespaces['b'])
   key=str(uuid.uuid4());ns=namespaces['a']
   check('legacy multi-db execute fails closed',not success(call('a',str(uuid.uuid4()))))
   check('first targeted execute',success(call('a',key,namespace=ns)))
   with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:results=list(pool.map(lambda _:call('a',key,namespace=ns),range(4)))
   check('concurrent retry original result',all(success(result) for result in results) and sql('multi_a','SELECT count(*) FROM public.points')=='1')
   check('retarget exact key rejected',call('b',key,namespace=ns)[0]==409)
   check('account receipt isolation',call('a',key,'lookup',ns,owner='3'*64)[0]==404)
   check('lookup original result',success(call('a',key,'lookup',ns)))
   check('reader denied',call('a',str(uuid.uuid4()),namespace=ns,role='reader')[0]==403)
   check('anonymous denied',call('a',str(uuid.uuid4()),namespace=ns,role='anonymous')[0]==401)
   check('explicit different namespace',success(call('b',key,namespace=namespaces['b'])))
   stop();start();check('process restart replay',success(call('a',key,namespace=ns)) and sql('multi_a','SELECT count(*) FROM public.points')=='1')
   a=control('a',ns);b=control('b',namespaces['b']);a=control('a',ns,'begin',a['revision'])
   check('per-db maintenance blocks A',not success(call('a',str(uuid.uuid4()),namespace=ns)))
   check('per-db maintenance preserves B',success(call('b',str(uuid.uuid4()),namespace=namespaces['b'])))
   a=control('a',ns,'capture',a['revision']);check('selected catalog coverage',a['check']=='CAPTURED_KEEP_EXTERNALLY' and len(a['manifest']['catalog']['layers'])==1)
   check('B recovery unchanged',control('b',namespaces['b'])['revision']==b['revision'])
  backup=E/'multi-a-backup.dump'
  cmd([B/'pg_dump.exe','-Fc','-h','127.0.0.1','-p',pport,'-U','multi_owner','-d','multi_a','-f',backup])
  backupsha=sha(backup.read_bytes());manifest=a['manifest']
  recovery_set=json.dumps({'version':1,'setId':str(uuid.uuid4()),'databaseIdentity':manifest['databaseIdentity'],'backupId':'owned-multi-a','backupSha256':backupsha,'manifestSha256':a['manifestDigest'],'catalogFingerprint':manifest['catalog']['fingerprint'],'targets':sorted(t['table'] for t in manifest['targets'])},separators=(',',':'))
  anchors[ns]=sha(recovery_set.encode());newgen=str(uuid.uuid4())
  confirmation={'x-tastegeo-recovery-set':base64.urlsafe_b64encode(recovery_set.encode()).decode().rstrip('='),'x-tastegeo-recovery-backup':backupsha,'x-tastegeo-recovery-restored':'yes'}
  stop()
  cmd([B/'pg_restore.exe','--clean','--if-exists','-h','127.0.0.1','-p',pport,'-U','multi_owner','-d','multi_a',backup])
  sql('multi_a',"UPDATE public.points SET label='inconsistent'")
  start();a=control('a',ns);a=control('a',ns,'confirm_restore',a['revision'],**confirmation)
  a=control('a',ns,'rotate',a['revision'],**{'x-tastegeo-recovery-generation':newgen})
  generations[ns]=newgen;stop();start()
  a=control('a',ns,'verify',a['revision'],**{'x-tastegeo-recovery-manifest':a['manifestDigest']})
  check('inconsistent restore blocked',a['phase']=='needs_verification' and a['check']!='MATCH')
  check('inconsistent restore cannot write',not success(call('a',str(uuid.uuid4()),namespace=ns,gen=newgen)))
  stop();cmd([B/'pg_restore.exe','--clean','--if-exists','-h','127.0.0.1','-p',pport,'-U','multi_owner','-d','multi_a',backup]);start()
  a=control('a',ns);a=control('a',ns,'confirm_restore',a['revision'],**confirmation)
  a=control('a',ns,'rotate',a['revision'],**{'x-tastegeo-recovery-generation':newgen})
  a=control('a',ns,'verify',a['revision'],**{'x-tastegeo-recovery-manifest':a['manifestDigest']})
  check('consistent restore verified',a['phase']=='verified' and a['check']=='MATCH')
  def resume(_):return call('a',str(uuid.uuid4()),'recovery',ns,gen=newgen,extra={'x-tastegeo-recovery-action':'resume','x-tastegeo-recovery-revision':a['revision'],'x-tastegeo-recovery-manifest':a['manifestDigest']})
  with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:resumes=list(pool.map(resume,range(2)))
  check('concurrent resume CAS',sorted(c for c,_ in resumes)==[200,409])
  check('old generation request blocked',call('a',key,namespace=ns)[0]==409)
  check('other database generation unchanged',control('b',namespaces['b'])['generation']==generation)
  # Drop a completed HTTP response at the socket; lookup/retry keeps the original key.
  lost=str(uuid.uuid4());raw=body('a','lost')
  request=(f'POST /rest/feature-edit-operations/v2.{ns}.{lost} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {admin}\r\nContent-Type: application/xml\r\nx-tastegeo-edit-owner: '+('1'*64)+'\r\nx-tastegeo-edit-digest: '+('2'*64)+f'\r\nx-tastegeo-edit-mode: execute\r\nx-tastegeo-edit-generation: {newgen}\r\nContent-Length: {len(raw)}\r\nConnection: close\r\n\r\n').encode()+raw
  with socket.create_connection(('127.0.0.1',nport)) as sock:sock.sendall(request)
  time.sleep(1)
  result=call('a',lost,'lookup',ns,gen=newgen,value='lost')
  if result[0]==202:result=call('a',lost,namespace=ns,gen=newgen,value='lost')
  check('response loss original-key recovery',success(result) and sql('multi_a',"SELECT count(*) FROM public.points WHERE label='lost'")=='1')
  stop();cmd([B/'pg_ctl.exe','-D',S/'postgres','-m','fast','-w','stop']);pgstarted=False
  # Native cannot accept requests until the owned DB is restored; no false completion.
  cmd([B/'pg_ctl.exe','-D',S/'postgres','-o','-p '+str(pport)+' -h 127.0.0.1','-l',E/'multi-postgres.log','-w','start']);pgstarted=True
  start();check('database restart replay',success(call('a',lost,namespace=ns,gen=newgen,value='lost')) and sql('multi_a',"SELECT count(*) FROM public.points WHERE label='lost'")=='1')
  report['status']='PARTIAL';report['remaining']=['process termination during commit','DB outage with Native alive','Admin route workflow validation']
  if '--complete' in sys.argv:fault_workflow(newgen)
except Exception as error:
 report['status']='FAILED';report['error']=type(error).__name__+': '+str(error)[:400]
 raise
finally:
 stop()
 if pgstarted:cmd([B/'pg_ctl.exe','-D',S/'postgres','-m','fast','-w','stop'])
 report['ownedProcessesStopped']=True
 (E/'multi-backend-http-result.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf8')
 shutil.rmtree(S)
