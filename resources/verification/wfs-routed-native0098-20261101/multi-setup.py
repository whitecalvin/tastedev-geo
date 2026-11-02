from pathlib import Path
import json,subprocess,sys
R=Path.cwd();E=Path(__file__).resolve().parent;pg=json.loads((E/'database.json').read_text());cli=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'
def run(label,database,sql):
 p=E/(label+'.sql');p.write_text(sql)
 with (E/(label+'.log')).open('wb') as log:r=subprocess.run([str(cli),'-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(pg['port']),'-U','life_owner','-d',database,'-f',str(p)],stdout=log,stderr=subprocess.STDOUT)
 assert r.returncode==0,label+' failed; inspect owned log'
base=''
for schema in ['reference','native']:
 base+=f'''CREATE TABLE {schema}.points_two (id serial PRIMARY KEY, name text NOT NULL UNIQUE, geom geometry(Point,4326));
INSERT INTO {schema}.points_two VALUES(1,'reserved',ST_SetSRID(ST_Point(127,37),4326));
SELECT setval('{schema}.points_two_id_seq',10);
GRANT SELECT,INSERT,UPDATE,DELETE ON {schema}.points_two TO wfs_routed_0098_app;
GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA {schema} TO wfs_routed_0098_app;
CREATE SCHEMA {schema}_ro AUTHORIZATION life_owner;
CREATE TABLE {schema}_ro.points (id serial PRIMARY KEY, name text NOT NULL, geom geometry(Point,4326));
INSERT INTO {schema}_ro.points VALUES(1,'readonly',ST_SetSRID(ST_Point(127,37),4326));
GRANT USAGE ON SCHEMA {schema}_ro TO wfs_routed_0098_app; GRANT SELECT ON {schema}_ro.points TO wfs_routed_0098_app;
'''
base+='CREATE DATABASE tastegeo_routed_b_0098_20261101 OWNER life_owner TEMPLATE template0 LOCALE_PROVIDER icu ICU_LOCALE \'und\';\n';run('multi-primary','tastegeo_routed_0098_20261101',base)
second='CREATE EXTENSION postgis;\n'
for schema in ['reference_b','native_b']:
 second+=f'''CREATE SCHEMA {schema} AUTHORIZATION life_owner;
CREATE TABLE {schema}.points (id serial PRIMARY KEY, name text NOT NULL UNIQUE, geom geometry(Point,4326));
INSERT INTO {schema}.points VALUES(1,'reserved',ST_SetSRID(ST_Point(127,37),4326));
SELECT setval('{schema}.points_id_seq',10);
GRANT USAGE ON SCHEMA {schema} TO wfs_routed_0098_app;
GRANT SELECT,INSERT,UPDATE,DELETE ON {schema}.points TO wfs_routed_0098_app;
GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA {schema} TO wfs_routed_0098_app;
'''
run('multi-second','tastegeo_routed_b_0098_20261101',second)
s=(E/'reference-setup.py').read_text();defs=s[:s.index('steps=[]')];exec(compile(defs,str(E/'reference-setup.py'),'exec'))
steps=[]
for store,schema,database,name,native in [('pg_same','reference','tastegeo_routed_0098_20261101','points_two','points_two'),('pg_b','reference_b','tastegeo_routed_b_0098_20261101','points_b','points'),('pg_ro','reference_ro','tastegeo_routed_0098_20261101','points_ro','points')]:
 body={'dataStore':{'name':store,'connectionParameters':{'host':'127.0.0.1','port':str(pg['port']),'database':database,'user':'wfs_routed_0098_app','dbtype':'postgis','schema':schema,'Expose primary keys':'true'}}}
 status,b=call('/rest/workspaces/qa/datastores','POST',body);assert status in [200,201],(store,status)
 status,b=call('/rest/workspaces/qa/datastores/'+store+'/featuretypes','POST',{'featureType':{'name':name,'nativeName':native,'title':'Routed '+name,'srs':'EPSG:4326','enabled':True}});assert status in [200,201],(name,status,b[:200]);steps.append({'store':store,'databaseGroup':'independent' if store=='pg_b' else 'primary','layer':name,'status':status})
(E/'multi-reference-setup.json').write_text(json.dumps(steps,indent=2)+'\n');print('Two isolated DBs, shared-backend alias and SELECT-only store ready')
