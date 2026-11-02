from pathlib import Path
import json,subprocess,os
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());cli=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe';proof=[]
for db,schemas in [(d['database'],['native','reference','native_ro','reference_ro']),('tastegeo_routed_b_0098_20261101',['native_b','reference_b'])]:
 for schema in schemas:
  q="SELECT rolsuper,rolcreatedb,rolcreaterole,has_schema_privilege('"+schema+"','CREATE'),has_table_privilege('"+schema+".points','UPDATE') FROM pg_roles WHERE rolname=current_user"
  v=subprocess.check_output([str(cli),'-X','-At','-h','127.0.0.1','-p',str(d['port']),'-U',d['applicationRole'],'-d',db,'-c',q],text=True).strip();expected='f|f|f|f|'+('f' if schema.endswith('_ro') else 't');assert v==expected,(schema,v)
  proof.append({'databaseGroup':'primary' if db==d['database'] else 'independent','schema':schema,'administrativeOrCreatePrivileges':False,'featureWrite':not schema.endswith('_ro')})
(E/'database-role-proof.json').write_text(json.dumps({'cases':proof,'pass':True,'scope':'Actual minimum-role readback on all six schemas'},indent=2)+'\n');print('Minimum role6schemas PASS')
