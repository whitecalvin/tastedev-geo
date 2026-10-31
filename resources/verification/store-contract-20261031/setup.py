from pathlib import Path
import json,os,socket,subprocess,uuid
R=Path.cwd();E=Path(__file__).resolve().parent;pg=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';data=E/'private/pgdata';data.parent.mkdir();assert not data.exists()
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
def run(n,args):
 with (E/(n+'.log')).open('wb') as f:subprocess.run([str(pg/(args[0]+'.exe'))]+args[1:],stdout=f,stderr=subprocess.STDOUT,env=env,check=True)
run('initdb',['initdb','-D',str(data),'-U','store_owner','-A','trust','--encoding=UTF8','--no-locale'])
run('pg-start',['pg_ctl','-D',str(data),'-l',str(E/'private/postgres.log'),'-o',f'-h 127.0.0.1 -p {port}','-w','start'])
base=['psql','-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(port),'-U','store_owner']
run('database-create',base+['-d','postgres','-c','CREATE DATABASE tastegeo_discovery_20261031'])
run('edit-database-create',base+['-d','postgres','-c','CREATE DATABASE tastegeo_edit_20261013'])
marker=uuid.uuid4().hex
run('discovery-extension',base+['-d','tastegeo_discovery_20261031','-c',f"CREATE EXTENSION postgis; CREATE ROLE store_app LOGIN; CREATE TABLE public.test_environment(marker text); INSERT INTO public.test_environment VALUES('{marker}'); GRANT SELECT ON public.test_environment TO store_app; GRANT CREATE ON DATABASE tastegeo_discovery_20261031 TO store_app;"])
run('edit-extension',base+['-d','tastegeo_edit_20261013','-c','CREATE EXTENSION postgis'])
(E/'private/environment.json').write_text(json.dumps({'port':port,'data':str(data),'marker':marker,'discoveryUrl':f'host=127.0.0.1 port={port} user=store_app dbname=tastegeo_discovery_20261031 sslmode=disable','editUrl':f'host=127.0.0.1 port={port} user=store_owner dbname=tastegeo_edit_20261013 sslmode=disable'},indent=2)+'\n')
print('Owned loopback PostGIS ready; application role has no superuser privileges.')
