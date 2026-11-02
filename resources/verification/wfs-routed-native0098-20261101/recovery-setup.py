from pathlib import Path
import json,subprocess,uuid
R=Path.cwd();E=Path(__file__).resolve().parent;private=E/'private';private.mkdir(exist_ok=True);pg=json.loads((E/'database.json').read_text());generation=str(uuid.uuid4());(private/'recovery-generation.json').write_text(json.dumps({'generation':generation})+'\n');cli=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'
# Only the columns used by ordinary generation/receipt operations are installed;
# this fixture does not claim the full operator restore-set protocol.
sql=f'''CREATE SCHEMA tastegeo_edit AUTHORIZATION life_owner;
CREATE TABLE tastegeo_edit.recovery(singleton boolean PRIMARY KEY,generation text NOT NULL,phase text NOT NULL);
INSERT INTO tastegeo_edit.recovery VALUES(true,'{generation}','normal');
CREATE TABLE tastegeo_edit.operations(key text PRIMARY KEY,scope text NOT NULL,digest text NOT NULL,result text NOT NULL);
GRANT USAGE ON SCHEMA tastegeo_edit TO wfs_routed_0098_app;
GRANT SELECT,UPDATE ON tastegeo_edit.recovery TO wfs_routed_0098_app;
GRANT SELECT,INSERT ON tastegeo_edit.operations TO wfs_routed_0098_app;
''';p=private/'receipt-fixture.sql';p.write_text(sql)
for db in ['tastegeo_routed_0098_20261101','tastegeo_routed_b_0098_20261101']:
 with (private/(db+'-receipt-setup.log')).open('wb') as log:r=subprocess.run([str(cli),'-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(pg['port']),'-U','life_owner','-d',db,'-f',str(p)],stdout=log,stderr=subprocess.STDOUT)
 assert r.returncode==0,'Owned receipt setup failed'
(E/'recovery-fixture-proof.json').write_text(json.dumps({'ownedDatabases':2,'runtimeDdl':False,'role':'wfs_routed_0098_app','receiptSelectInsert':True,'generationSelectUpdate':True,'scope':'Ordinary execute/lookup/generation only; no full restore-set acceptance; synthetic generation stored only under private fixture directory'},indent=2)+'\n');print('Owned receipt fixtures installed in both test DBs; no existing keys changed')
