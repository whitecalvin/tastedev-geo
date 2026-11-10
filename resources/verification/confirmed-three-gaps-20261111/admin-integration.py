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
  with (E/'admin-pg-control.log').open('ab') as log:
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
 log=(E/('admin-native-runtime-'+str(len(report['checks']))+'.log')).open('wb');handles.append(log)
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
 cmd([B/'pg_ctl.exe','-D',S/'postgres','-o','-p '+str(pport)+' -h 127.0.0.1','-l',E/'admin-postgres.log','-w','start']);pgstarted=True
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

 assert Path(sql('postgres',"SELECT current_setting('data_directory')")).resolve()==(S/'postgres').resolve()
 sql('multi_a','CREATE SCHEMA multi_locks AUTHORIZATION multi_app;')
 ddl_source=R/'resources/verification/wfs-global-levels-qualified-20261031/lock-schema.sql'
 ddl=ddl_source.read_text().replace('SET ROLE wfs_app;','SET ROLE multi_app;').replace('native.policy_','multi_locks.wfs_')
 sql('multi_a',ddl)
 env.update(POSTGIS_URL=env['TASTEGEO_MULTI_A'],GEOSERVER_RS_LOCK_SCHEMA='multi_locks',GEOSERVER_RS_LOCK_PREFIX='wfs')
 sql('multi_a',"INSERT INTO public.points(label,geom) SELECT 'row-'||i,ST_SetSRID(ST_MakePoint(124+i,34+i),4326) FROM generate_series(1,5)i;")
 state=json.loads((S/'state.json').read_text());state['catalog']['resource_metadata']={'qa:a':{'title':'Owned PostGIS browser fixture','geographic_bounds':{'min_x':'125','min_y':'35','max_x':'129','max_y':'39'},'native_bounds':{'min_x':'125','min_y':'35','max_x':'129','max_y':'39','crs':'EPSG:4326'}}};(S/'state.json').write_text(json.dumps(state))
 report['lockDdlSha256']=sha(ddl_source.read_bytes());start()
 parent=E/'admin-browser';parent.mkdir(exist_ok=True)
 drivers=['admin-feature-browser.mjs','admin-recovery-browser.mjs']
 if '--resume-recovery' in sys.argv:
  prior=parent/'admin-feature-browser/admin-browser.json';first=json.loads(prior.read_text(encoding='utf8'));assert first['complete'] and first['ownedAdminStopped']
  report['reusedBrowser']={'receipt':str(prior.relative_to(E)),'sha256':sha(prior.read_bytes()),'actualFixture':'PostGIS public.points; the copied legacy driver scope label says Shapefile and is not authoritative','nativeSha256':report['nativeSha256'],'reuseReason':'Only prepare-mode HTTP503 presentation changed after the passed success/conflict driver; the recovery driver rechecks that error on the newly compiled Admin.'}
  drivers=['admin-recovery-browser.mjs']
 for driver in drivers:
  out=parent/driver.removesuffix('.mjs');assert not out.exists();out.mkdir()
  configuration={'native':{'url':base,'auth':'Bearer '+admin},'workspace':'qa','store':'a','out':str(out),'generation':generation,'featureWorkflow':True}
  with (out/'driver.log').open('wb') as log:
   result=subprocess.run(['node',str(E/driver)],input=json.dumps(configuration).encode(),cwd=R,env=env,stdout=log,stderr=subprocess.STDOUT,timeout=420)
  browser=json.loads((out/'admin-browser.json').read_text(encoding='utf8'));report['checks'].append({'driver':driver,'exit':result.returncode,'receipt':str((out/'admin-browser.json').relative_to(E)),'sha256':sha((out/'admin-browser.json').read_bytes())})
  assert result.returncode==0 and browser['complete'] and browser['ownedAdminStopped'],driver
  assert sql('multi_a','SELECT count(*) FROM public.points')=='5'
  if driver=='admin-feature-browser.mjs':sql('multi_a',"UPDATE public.points SET label='row-3' WHERE id=3;")
 report['status']='ADMIN_ACCEPTED';report['row3']=sql('multi_a','SELECT label FROM public.points WHERE id=3');assert report['row3']=='lost-response'
except Exception as error:
 report['status']='FAILED';report['error']=type(error).__name__+': '+str(error)[:400]
 raise
finally:
 stop()
 if pgstarted:cmd([B/'pg_ctl.exe','-D',S/'postgres','-m','fast','-w','stop'])
 report['ownedProcessesStopped']=True
 (E/'admin-integration-result.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf8')
 shutil.rmtree(S)
