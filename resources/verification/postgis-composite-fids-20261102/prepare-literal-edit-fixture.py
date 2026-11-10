from pathlib import Path
import hashlib, json, os, subprocess
R=Path.cwd();E=Path(__file__).resolve().parent
d=json.loads((E/'private/environment.json').read_text())
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))};env['PGCLIENTENCODING']='UTF8'
psql=[str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
record=E/'literal-edit-fixture.json';assert not record.exists(),'Existing workflow checkpoint must be resumed, never recreated'
baseline=sql("SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t")
assert sql('SELECT count(*) FROM composite.literal_assets')=='13'
assert sql("SELECT to_regclass('composite.literal_default_assets') IS NULL")=='t'
sql("""BEGIN;
INSERT INTO composite.literal_assets(tenant,part,label) VALUES ('복구 ,/&',71,'literal-original');
CREATE TABLE composite.literal_default_assets (tenant text NOT NULL DEFAULT '서울 a,b/&', part bigint GENERATED ALWAYS AS IDENTITY, label text DEFAULT 'default-original', geom geometry(Point,4326) DEFAULT ST_Point(127,37,4326), PRIMARY KEY(tenant,part));
GRANT SELECT,INSERT,UPDATE,DELETE ON composite.literal_default_assets TO store_app;
GRANT USAGE,SELECT ON SEQUENCE composite.literal_default_assets_part_seq TO store_app;
COMMIT;""")
record.write_text(json.dumps({'ownedOnly':True,'publicId':'literal_assets.복구 ,/&.71','originalRows':13,'originalTableSha256':hashlib.sha256(baseline.encode()).hexdigest(),'initialLabel':'literal-original'},ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print('One owned literal edit row prepared; thirteen comparison rows preserved')
