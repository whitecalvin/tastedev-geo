from pathlib import Path
import json,os,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());B=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin';env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))};base=[str(B/'psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d',d['database']]
assert subprocess.check_output(base+['-c','SELECT marker FROM public.test_environment'],env=env,text=True).strip()==d['workflowMarker']
sql=(R/'resources/verification/wfs-global-levels-qualified-20261031/lock-schema.sql').read_text().replace('wfs_app',d['applicationRole'])+'\nRESET ROLE;\n'
for table in ['tokens','features','mutations']:sql+=f'CREATE INDEX policy_{table}_expires_idx ON native.policy_{table}(expires_at);\n'
sql+='CREATE INDEX policy_mutations_permit_idx ON native.policy_mutations(permit_id);\n'
for schema in ['native','reference']:
    sql+=f'ALTER SCHEMA {schema} OWNER TO life_owner; GRANT USAGE ON SCHEMA {schema} TO {d["applicationRole"]}; GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA {schema} TO {d["applicationRole"]};\n'
for table in ['native.points','reference.points','native.policy_tokens','native.policy_features','native.policy_mutations']:sql+=f'ALTER TABLE {table} OWNER TO life_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON {table} TO {d["applicationRole"]};\n'
# Serial sequence ownership follows ALTER TABLE OWNER. Grant again after the transfer.
sql+=f'GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA native,reference TO {d["applicationRole"]};\n'
(E/'lock-and-role.sql').write_text(sql)
with (E/'lock-and-role.log').open('wb') as f:subprocess.run(base+['-f',str(E/'lock-and-role.sql')],env=env,stdout=f,stderr=subprocess.STDOUT,check=True)
out=subprocess.check_output(base[:-4]+['-U',d['applicationRole'],'-d',d['database'],'-c',"SELECT rolsuper,rolcreatedb,rolcreaterole,has_schema_privilege('native','CREATE'),has_schema_privilege('reference','CREATE'),has_table_privilege('native.points','UPDATE'),has_table_privilege('native.policy_tokens','INSERT') FROM pg_roles WHERE rolname=current_user"],env=env,text=True).strip();assert out=='f|f|f|f|f|t|t',out
(E/'minimum-role-proof.json').write_text(json.dumps({'role':d['applicationRole'],'superuser':False,'createDatabase':False,'createRole':False,'schemaCreate':False,'featureDml':True,'lockDml':True,'migrationByFixtureOwner':True,'ownedMarkerVerified':True},indent=2)+'\n')
(E/'native-setup-precondition.json').write_text(json.dumps({'reason':'Current durable lock connect verifies operator-provisioned tables; it never auto-creates them. Initial missing-table bootstrap failed closed.','fixed':'Applied explicit lock DDL only in new owned DB, then transferred schema/table ownership and granted ordinary role DML without schema CREATE.','failedStatePreserved':'native-write-final/server.log','productPolicyWeakened':False},indent=2)+'\n');print('Lock migration prepared by owner; actual app role has DML but no superuser/DB/role/schema CREATE.')
