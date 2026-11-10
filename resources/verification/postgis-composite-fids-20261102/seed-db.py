from pathlib import Path
import json, os, subprocess

R = Path.cwd()
E = Path(__file__).resolve().parent
B = R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
d = json.loads((E/'private/environment.json').read_text())
env = {k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
base = [str(B/'psql.exe'), '-X', '-At', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', str(d['port']), '-U', 'life_owner']
def sql(db, command):
    return subprocess.check_output(base+['-d', db, '-c', command], env=env, text=True).strip()

assert Path(sql('postgres', "SELECT current_setting('data_directory')")).resolve() == (E/'private/pgdata').resolve()
sql('postgres', 'CREATE DATABASE tastegeo_composite_20261102 OWNER store_app')
sql('tastegeo_composite_20261102', "CREATE EXTENSION postgis; CREATE TABLE public.test_environment(marker text NOT NULL); GRANT SELECT ON public.test_environment TO store_app")
sql('tastegeo_composite_20261102', "INSERT INTO public.test_environment VALUES('"+d['marker'].replace("'", "''")+"')")
sql('tastegeo_composite_20261102', "SET ROLE store_app; CREATE SCHEMA composite; CREATE TABLE composite.assets(part bigint NOT NULL, tenant text NOT NULL, label text NOT NULL DEFAULT 'original', geom geometry(Point,4326) DEFAULT ST_Point(127,37,4326), PRIMARY KEY(tenant,part) INCLUDE(label)); INSERT INTO composite.assets(part,tenant) VALUES(7,'north'),(8,'north'),(7,'south'),(7,'assets')")
d['compositeUrl'] = f"host=127.0.0.1 port={d['port']} dbname=tastegeo_composite_20261102 user=store_app sslmode=disable"
(E/'private/environment.json').write_text(json.dumps(d, indent=2)+'\n', encoding='utf-8', newline='\n')
print('Fresh owned composite database seeded; copied original databases retained.', flush=True)
