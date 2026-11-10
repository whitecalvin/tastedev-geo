from pathlib import Path
import json, os, subprocess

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
sql("""SET ROLE store_app;
CREATE TABLE composite.uuid_assets (part bigint NOT NULL, identity uuid NOT NULL, label text DEFAULT 'original', geom geometry(Point,4326) DEFAULT ST_Point(127,37,4326), PRIMARY KEY(identity,part));
INSERT INTO composite.uuid_assets(identity,part) VALUES('abcdefab-1234-5678-9abc-123456789abc',7),('abcdefab-1234-5678-9abc-123456789abc',8);
CREATE TABLE composite.numeric_assets (amount numeric(30,0) NOT NULL, tenant text NOT NULL, label text DEFAULT 'original', geom geometry(Point,4326) DEFAULT ST_Point(127,37,4326), PRIMARY KEY(tenant,amount));
INSERT INTO composite.numeric_assets(tenant,amount) VALUES('north',9007199254740992),('north',9007199254740993);
CREATE TABLE composite.generated_assets (part bigint GENERATED ALWAYS AS IDENTITY, tenant text NOT NULL DEFAULT 'north.east', geom geometry(Point,4326) DEFAULT ST_Point(127,37,4326), PRIMARY KEY(tenant,part));
""")
print('Owned-only UUID, exact numeric and generated-key rejection fixtures created.', flush=True)
