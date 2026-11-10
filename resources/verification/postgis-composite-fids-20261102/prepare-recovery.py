from pathlib import Path
import hashlib, json, os, subprocess, uuid

R = Path.cwd()
E = Path(__file__).resolve().parent
B = R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
d = json.loads((E/'private/environment.json').read_text())
env = {k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
base = [str(B/'psql.exe'), '-X', '-At', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', str(d['port']), '-U', 'life_owner', '-d', 'tastegeo_composite_20261102']
def sql(command):
    return subprocess.check_output(base+['-c',command], env=env, text=True).strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve() == (E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment') == d['marker']
assert sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND usename='store_app'") == '0'
source = R/'resources/guides/recovery-actions-20261021/fixture.sql'
fixture = source.read_text(encoding='utf-8').split('CREATE EXTENSION postgis; CREATE SCHEMA qa_publish;')[0]
assert 'CREATE ROLE' not in fixture and 'DROP ' not in fixture
generation = str(uuid.uuid4())
fixture = fixture.replace('11111111-1111-4111-8111-111111111111', generation)
with (E/'recovery-schema-apply.log').open('wb') as log:
    subprocess.run(base, input=fixture.encode('utf-8'), env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
sql("""ALTER DATABASE tastegeo_composite_20261102 OWNER TO life_owner;
ALTER SCHEMA composite OWNER TO life_owner;
ALTER TABLE composite.assets OWNER TO life_owner;
ALTER TABLE composite.uuid_assets OWNER TO life_owner;
ALTER TABLE composite.numeric_assets OWNER TO life_owner;
ALTER TABLE composite.generated_assets OWNER TO life_owner;
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public,composite,tastegeo_edit,edit_locks TO store_app;
GRANT SELECT,INSERT,UPDATE,DELETE ON ALL TABLES IN SCHEMA composite TO store_app;
GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA composite TO store_app;
GRANT SELECT,INSERT ON tastegeo_edit.operations,tastegeo_edit.recovery_events TO store_app;
GRANT SELECT,UPDATE ON tastegeo_edit.recovery TO store_app;
GRANT SELECT ON tastegeo_edit.recovery_spec,tastegeo_edit.recovery_targets TO store_app;
GRANT EXECUTE ON FUNCTION tastegeo_edit.lock_recovery_targets() TO store_app;
GRANT SELECT,INSERT,UPDATE,DELETE ON ALL TABLES IN SCHEMA edit_locks TO store_app;
INSERT INTO tastegeo_edit.recovery_targets VALUES('composite','assets'),('composite','uuid_assets'),('composite','numeric_assets');
UPDATE tastegeo_edit.recovery SET phase='normal';
""")
proof = json.loads(sql("""SELECT json_build_object(
'databaseOwner',pg_get_userbyid(datdba),
'appOwnsDatabase',datdba=(SELECT oid FROM pg_roles WHERE rolname='store_app'),
'appCanCreateSchema',has_database_privilege('store_app',datname,'CREATE'),
'appCanCreateFeatureObjects',has_schema_privilege('store_app','composite','CREATE'),
'appCanAlterRecoveryRegistry',has_table_privilege('store_app','tastegeo_edit.recovery_targets','INSERT,UPDATE,DELETE'),
'assetsRows',(SELECT count(*) FROM composite.assets),
'recoveryTargets',(SELECT count(*) FROM tastegeo_edit.recovery_targets)) FROM pg_database WHERE datname=current_database()"""))
assert not proof['appOwnsDatabase'] and not proof['appCanCreateSchema'] and not proof['appCanCreateFeatureObjects'] and not proof['appCanAlterRecoveryRegistry']
assert proof['assetsRows'] == 4 and proof['recoveryTargets'] == 4
proof.update(operatingDataTouched=False, source=source.relative_to(R).as_posix(), sourceSha256=hashlib.sha256(source.read_bytes()).hexdigest(), initialState='normal in fresh owned DB only; later maintenance/restore scenarios must use the actual recovery protocol')
(E/'minimum-role-proof.json').write_text(json.dumps(proof,indent=2)+'\n',encoding='utf-8',newline='\n')
d['generation'] = generation
(E/'private/environment.json').write_text(json.dumps(d,indent=2)+'\n',encoding='utf-8',newline='\n')
print('Existing recovery schema applied only to new owned DB; application DDL/ownership/registry writes denied.',flush=True)
