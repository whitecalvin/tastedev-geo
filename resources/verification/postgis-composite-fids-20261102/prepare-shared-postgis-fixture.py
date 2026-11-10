"""Add one marked control relation to the existing owned cluster, never replace it."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import uuid

E = Path(__file__).resolve().parent
R = Path.cwd()
path = E / 'shared-postgis-schema-fixture.json'
assert not path.exists(), 'Resume the existing marked control relation'
d = json.loads((E / 'private/environment.json').read_text())
env = {k: v for k, v in os.environ.items() if not k.startswith(('PG', 'POSTGIS'))}
env['PGCLIENTENCODING'] = 'UTF8'
psql = [str(R / 'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),
        '-X', '-At', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', str(d['port']),
        '-U', 'life_owner', '-d', 'tastegeo_composite_20261102']
def sql(query):
    return subprocess.check_output(psql, input=query.encode(), env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve() == (E / 'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment') == d['marker']
assert sql("SELECT to_regclass('composite.unicode_keys') IS NULL") == 't'
tag = 'tastegeo_shared_schema_' + uuid.uuid4().hex
record = {'status': 'PREPARING_NEW_CONTROL_RELATION', 'schema': 'composite',
          'table': 'unicode_keys', 'tag': tag, 'operatingDataTouched': False,
          'originalFixturesPreserved': True}
path.write_text(json.dumps(record, indent=2) + '\n')
sql('BEGIN; CREATE TABLE composite.unicode_keys ("순번" bigint NOT NULL, '
    '"구역" text NOT NULL, label text, geom geometry(Point,4326), PRIMARY KEY("구역","순번")); '
    "COMMENT ON TABLE composite.unicode_keys IS '" + tag + "'; "
    'GRANT SELECT, INSERT, UPDATE, DELETE ON composite.unicode_keys TO store_app; '
    "INSERT INTO composite.unicode_keys(\"순번\",\"구역\",label) VALUES(9,'control','control-original'); COMMIT;")
rows = sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.unicode_keys t')
record.update(status='READY_RETAINED_CONTROL_RELATION', rows=1,
              rowsSha256=hashlib.sha256(rows.encode()).hexdigest())
path.write_text(json.dumps(record, indent=2) + '\n')
print('One new marked control relation ready; original fixture tables, rows and keys retained.')
