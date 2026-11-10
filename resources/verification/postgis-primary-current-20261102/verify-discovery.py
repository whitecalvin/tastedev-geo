from pathlib import Path
import hashlib,json,os,re,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;B=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
d=read(E/'private/environment.json');env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};env.update(TASTEGEO_DISCOVERY_TEST_URL=d['discoveryUrl'],TASTEGEO_DISCOVERY_MARKER=d['marker'],RUST_TEST_THREADS='1',TEMP=str(E/'private/tmp'),TMP=str(E/'private/tmp'))
base=[str(B/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner']
def sql(db,q):return subprocess.check_output(base+['-d',db,'-c',q],env=env,text=True).strip()
assert Path(sql('tastegeo_lifecycle_20261031',"SELECT current_setting('data_directory')")).resolve()==Path(d['data']).resolve()
assert sql('tastegeo_lifecycle_20261031','SELECT marker FROM public.test_environment')==d['marker']
records=[]
for mode,backup in [('debug','preserved_original_discovery_20261102'),('release','preserved_debug_discovery_20261102')]:
 gate=read(E/(mode+'-gate.json'));assert gate['exit']==0 and not gate['changedDuringGate']
 for n,h in gate['inputs'].items():assert sha(R/n)==h,n
 assert sql('postgres',"SELECT count(*) FROM pg_database WHERE datname='"+backup+"'")=='0'
 assert sql('postgres',"SELECT count(*) FROM pg_stat_activity WHERE datname='tastegeo_discovery_20261031'")=='0'
 assert sql('tastegeo_discovery_20261031',"SELECT json_agg(t) FROM (SELECT id,label,ST_AsEWKB(geom)::text geom FROM discovery.included ORDER BY id)t")==d['before']
 sql('postgres','ALTER DATABASE tastegeo_discovery_20261031 RENAME TO '+backup)
 sql('postgres','CREATE DATABASE tastegeo_discovery_20261031 OWNER store_app')
 sql('tastegeo_discovery_20261031',"CREATE EXTENSION postgis; CREATE TABLE public.test_environment(marker text NOT NULL); INSERT INTO public.test_environment VALUES('"+d['marker'].replace("'","''")+"'); GRANT SELECT ON public.test_environment TO store_app")
 log_text=(E/(mode+'.log')).read_text(encoding='utf-8');match=re.search(r'Running tests[\\/]isolated_discovery\.rs \(([^)]+\.exe)\)',log_text);assert match
 exe=R/match.group(1);command=[str(exe),'--ignored','--exact','isolated_primary_key_include_and_composite_safety','--nocapture','--test-threads=1'];start=time.monotonic()
 with (E/(mode+'-discovery.log')).open('wb') as log:p=subprocess.run(command,env=env,stdout=log,stderr=subprocess.STDOUT)
 row={'mode':mode,'exit':p.returncode,'seconds':round(time.monotonic()-start,2),'executableSha256':sha(exe),'logSha256':sha(E/(mode+'-discovery.log')),'previousFixturePreservedAs':backup,'ordinaryRole':'store_app'};records.append(row);(E/'discovery-progress.json').write_text(json.dumps(records,indent=2)+'\n',encoding='utf-8',newline='\n');assert p.returncode==0,mode
 assert sql('tastegeo_discovery_20261031',"SELECT json_agg(t) FROM (SELECT id,label,ST_AsEWKB(geom)::text geom FROM discovery.included ORDER BY id)t")==d['before']
 print(mode+' actual discovery/composite rejection/INCLUDE stable ID/one-row rollback PASS',flush=True)
(E/'discovery-gates.json').write_text(json.dumps({'pass':True,'cases':records,'liveCasesEach':1,'remainingIgnoredEach':16,'originalCloneDataPreserved':True,'operatingDataTouched':False,'scope':'Only exact previously ignored primary-key regression ran against fresh owned databases. Original and Debug fixture DBs were renamed and retained, never dropped. Not full composite FID or WFS write profile qualification.'},indent=2)+'\n',encoding='utf-8',newline='\n')
