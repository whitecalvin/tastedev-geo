from pathlib import Path
import json,subprocess,socket,os
r=Path.cwd();p=r/'resources/verification/ows-exception-profiles-20261031';pg=r/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';data=p/'pgdata';assert not data.exists()
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))};(p/'tmp').mkdir();env.update(TEMP=str(p/'tmp'),TMP=str(p/'tmp'))
def run(n,args):
 with (p/(n+'.log')).open('wb') as f:subprocess.run([str(pg/(args[0]+'.exe'))]+args[1:],stdout=f,stderr=subprocess.STDOUT,env=env,check=True)
run('initdb',['initdb','-D',str(data),'-U','wfs_owner','-A','trust','--encoding=UTF8','--no-locale'])
run('pg-start',['pg_ctl','-D',str(data),'-l',str(p/'postgres.log'),'-o',f'-h 127.0.0.1 -p {port}','-w','start'])
(p/'database.json').write_text(json.dumps({'port':port,'data':str(data),'database':'postgres','owner':'wfs_owner','host':'127.0.0.1'},indent=2)+'\n')
sql="""CREATE EXTENSION postgis;
CREATE ROLE wfs_app LOGIN;
CREATE SCHEMA reference AUTHORIZATION wfs_app; CREATE SCHEMA native AUTHORIZATION wfs_app;
CREATE TABLE reference.points (id serial PRIMARY KEY, name text NOT NULL, geom geometry(Point,4326));
CREATE TABLE native.points (LIKE reference.points INCLUDING ALL);
ALTER TABLE reference.points OWNER TO wfs_app; ALTER TABLE native.points OWNER TO wfs_app;
GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA reference TO wfs_app;
INSERT INTO reference.points VALUES(1,'seed',ST_SetSRID(ST_Point(127,37),4326));
INSERT INTO native.points VALUES(1,'seed',ST_SetSRID(ST_Point(127,37),4326));
SELECT setval('reference.points_id_seq',10); SELECT current_setting('data_directory'),postgis_version();
"""
(p/'fixture.sql').write_text(sql)
run('fixture',['psql','-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(port),'-U','wfs_owner','-d','postgres','-f',str(p/'fixture.sql')])
print('Owned isolated PostGIS fixture ready on loopback')
