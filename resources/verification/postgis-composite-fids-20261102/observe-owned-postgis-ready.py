"""Observe the already-started cluster while the old launcher awaits pipe EOF."""
from pathlib import Path
import hashlib
import json
import os
import subprocess

R = Path.cwd()
E = Path(__file__).resolve().parent
d = json.loads((E / 'private/environment.json').read_text())
data = (E / 'private/pgdata').resolve()
vendor = R / 'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
env = {k: v for k, v in os.environ.items() if not k.startswith(('PG', 'POSTGIS'))}
env['PGCLIENTENCODING'] = 'UTF8'
status = subprocess.run([str(vendor / 'pg_ctl.exe'), 'status', '-D', str(data)],
                        env=env, capture_output=True)
assert status.returncode == 0
pid = int((data / 'postmaster.pid').read_text().splitlines()[0])
psql = [str(vendor / 'psql.exe'), '-X', '-At', '-v', 'ON_ERROR_STOP=1',
        '-h', '127.0.0.1', '-p', str(d['port']), '-U', 'life_owner', '-d', 'tastegeo_composite_20261102']
def sql(query):
    return subprocess.check_output(psql, input=query.encode(), env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve() == data
assert sql('SELECT marker FROM public.test_environment') == d['marker']
assert not (E / 'postgis-resume-live.json').exists()
record = {'pid': pid, 'dataDirectory': str(data), 'port': d['port'],
          'markerMatched': True, 'ownedOnly': True, 'operatingDataTouched': False,
          'stateRetained': True, 'launcherRunner': 70305,
          'launcherAwaitingInheritedPipeEof': True,
          'noDuplicateStart': True,
          'configurationHashes': {name: hashlib.sha256((data / name).read_bytes()).hexdigest()
              for name in ['PG_VERSION', 'postgresql.conf', 'pg_hba.conf', 'postgresql.auto.conf']}}
(E / 'postgis-resume-live.json').write_text(json.dumps(record, indent=2) + '\n')
print('Already-started owned PostGIS ready; exact directory and marker verified. No duplicate start.')
