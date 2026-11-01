from pathlib import Path
import json,os,socket,subprocess,uuid
R=Path.cwd();E=Path(__file__).resolve().parent;P=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';private=E/'private';private.mkdir();data=private/'pgdata';env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))}
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
def run(name,args):
 with (E/(name+'.log')).open('wb') as f:subprocess.run(args,env=env,stdout=f,stderr=subprocess.STDOUT,check=True)
run('initdb',[str(P/'initdb.exe'),'-D',str(data),'-U','life_owner','-A','trust','--encoding=UTF8','--no-locale'])
tls=private/'tls';tls.mkdir();openssl=Path('C:/Program Files/Git/usr/bin/openssl.exe')
with (E/'certificate.log').open('wb') as log:
 def cert(args):subprocess.run([str(openssl),*args],env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
 ext=tls/'server.ext';ext.write_text('basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost\n')
 for ca,leaf in [('ca1','server'),('ca2','next')]:
  cert(['req','-x509','-newkey','rsa:2048','-noenc','-days','2','-subj','/CN=Native0098 isolated '+ca,'-addext','basicConstraints=critical,CA:TRUE','-keyout',str(tls/(ca+'.key')),'-out',str(tls/(ca+'.crt'))])
  cert(['req','-new','-newkey','rsa:2048','-noenc','-subj','/CN=localhost','-keyout',str(tls/(leaf+'.key')),'-out',str(tls/(leaf+'.csr'))])
  cert(['x509','-req','-in',str(tls/(leaf+'.csr')),'-CA',str(tls/(ca+'.crt')),'-CAkey',str(tls/(ca+'.key')),'-CAcreateserial','-days','2','-extfile',str(ext),'-out',str(tls/(leaf+'.crt'))])
with (data/'postgresql.conf').open('a') as f:f.write(f"\nport={port}\nlisten_addresses='127.0.0.1,::1'\n"+"\nssl=on\nssl_cert_file='"+(tls/'server.crt').as_posix()+"'\nssl_key_file='"+(tls/'server.key').as_posix()+"'\n")
run('pg-start',[str(P/'pg_ctl.exe'),'-D',str(data),'-l',str(private/'postgres.log'),'-o',f'-p {port}','-w','start'])
base=[str(P/'psql.exe'),'-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(port),'-U','life_owner']
run('database',base+['-d','postgres','-c',"CREATE DATABASE tastegeo_lifecycle_20261031 TEMPLATE template0 LOCALE_PROVIDER icu ICU_LOCALE 'und'"])
marker=uuid.uuid4().hex
sql=f"CREATE EXTENSION postgis; CREATE ROLE life_app LOGIN; CREATE SCHEMA sandbox AUTHORIZATION life_app; CREATE TABLE public.test_environment(marker text); INSERT INTO public.test_environment VALUES('{marker}'); GRANT SELECT ON public.test_environment TO life_app; CREATE TABLE sandbox.points(id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,name text NOT NULL UNIQUE,geom geometry(Point,4326)); INSERT INTO sandbox.points(name,geom) VALUES('seed',ST_Point(127,37,4326)); ALTER TABLE sandbox.points OWNER TO life_app;"
run('fixture',base+['-d','tastegeo_lifecycle_20261031','-c',sql])
run('edit-database',base+['-d','postgres','-c','CREATE DATABASE tastegeo_edit_20261013']);run('edit-extension',base+['-d','tastegeo_edit_20261013','-c','CREATE EXTENSION postgis'])
common=f'host=127.0.0.1 port={port} dbname=tastegeo_lifecycle_20261031 sslmode=disable connect_timeout=1'
(private/'environment.json').write_text(json.dumps({'port':port,'data':str(data),'marker':marker,'url':common+' user=life_app','adminUrl':common+' user=life_owner','editUrl':f'host=127.0.0.1 port={port} user=life_owner dbname=tastegeo_edit_20261013 sslmode=disable','certificate':str(tls/'server.crt')},indent=2)+'\n');print('New loopback PostGIS with owned self-signed TLS certificate and minimum application role ready.')
