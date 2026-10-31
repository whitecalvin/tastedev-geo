from pathlib import Path
import json,subprocess,sys
r=Path.cwd();e=r/'resources/verification/wfs-global-levels-20261031';pg=json.loads((e/'database.json').read_text());cli=r/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'
sql='ALTER SCHEMA reference OWNER TO wfs_owner; ALTER SCHEMA native OWNER TO wfs_owner;\n'
for t in ['reference.points','native.points','native.policy_tokens','native.policy_features','native.policy_mutations']:sql+=f'ALTER TABLE {t} OWNER TO wfs_owner; GRANT SELECT,INSERT,UPDATE,DELETE ON {t} TO wfs_app;\n'
sql+='GRANT USAGE ON SCHEMA reference,native TO wfs_app; GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA reference,native TO wfs_app;\n'
(e/'minimum-role.sql').write_text(sql)
with (e/'minimum-role.log').open('wb') as log:subprocess.run([str(cli),'-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(pg['port']),'-U','wfs_owner','-d','postgres','-f',str(e/'minimum-role.sql')],stdout=log,stderr=subprocess.STDOUT,check=True)
result=subprocess.check_output([str(cli),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','wfs_app','-d','postgres','-c',"SELECT rolsuper,rolcreatedb,rolcreaterole,has_schema_privilege('native','CREATE'),has_schema_privilege('reference','CREATE'),has_table_privilege('native.points','UPDATE'),has_table_privilege('native.policy_tokens','INSERT') FROM pg_roles WHERE rolname=current_user"],text=True).strip();assert result=='f|f|f|f|f|t|t',result
(e/'minimum-role-proof.json').write_text(json.dumps({'role':'wfs_app','superuser':False,'createDatabase':False,'createRole':False,'createNativeSchemaObjects':False,'createReferenceSchemaObjects':False,'featureUpdate':True,'lockInsert':True,'ownedClusterOnly':True},indent=2)+'\n')
auth=json.loads((e/'native-write-final/auth.json').read_text());nb=json.loads((e/'native-write-final-live.json').read_text())['baseUrl'];gb=json.loads((e/'reference-live.json').read_text())['baseUrl']
for base,label,args in [(gb,'reference-minimum-role',[]),(nb,'native-minimum-role',[auth['admin'],auth['reader']])]:
 with (e/(label+'.log')).open('wb') as log:completed=subprocess.run([sys.executable,'-B',str(e/'workflow.py'),base,label,*args],stdout=log,stderr=subprocess.STDOUT)
 assert completed.returncode==0,label+' failed; inspect owned log (no credentials)'
print('Minimum-role DB and both workflow96 PASS')
