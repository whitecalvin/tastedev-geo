"""Resume only the stopped retained fixture cluster; never initialize or replace it."""
from pathlib import Path
import hashlib
import json
import os
import socket
import subprocess
import time

R = Path.cwd()
E = Path(__file__).resolve().parent
d = json.loads((E / 'private/environment.json').read_text())
data = (E / 'private/pgdata').resolve()
assert data.is_relative_to(E.resolve()) and (data / 'PG_VERSION').is_file()
vendor = R / 'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
ctl = str(vendor / 'pg_ctl.exe')
env = {k: v for k, v in os.environ.items() if not k.startswith(('PG', 'POSTGIS'))}
env.update(PGCLIENTENCODING='UTF8', TEMP=str(E / 'private/tmp'), TMP=str(E / 'private/tmp'))
assert subprocess.run([ctl, 'status', '-D', str(data)], capture_output=True, env=env).returncode == 3
with socket.socket() as probe:
    probe.bind(('127.0.0.1', d['port']))
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
inputs = {name: sha(data / name) for name in ['PG_VERSION', 'postgresql.conf', 'pg_hba.conf', 'postgresql.auto.conf']}
log = E / 'private/postgres-runtime-resume.log'
stop = E / 'private/postgis-resume-stop'
assert not stop.exists()
owned_started = False
try:
    # Windows descendants can inherit captured pipe handles even after pg_ctl
    # exits. A private file lets wait() observe pg_ctl rather than waiting for
    # PostgreSQL itself to close stdout. Do not restart an already-ready DB.
    with (E / 'private/postgres-resume-launcher.log').open('ab') as launcher_log:
        result = subprocess.run([ctl, 'start', '-w', '-t', '45', '-D', str(data),
            '-l', str(log), '-o', '-h 127.0.0.1 -p ' + str(d['port'])],
            env=env, stdout=launcher_log, stderr=subprocess.STDOUT)
    assert result.returncode == 0, 'Owned PostGIS start failed; inspect private resume log'
    owned_started = True
    pid = int((data / 'postmaster.pid').read_text().splitlines()[0])
    psql = [str(vendor / 'psql.exe'), '-X', '-At', '-v', 'ON_ERROR_STOP=1',
        '-h', '127.0.0.1', '-p', str(d['port']), '-U', 'life_owner', '-d', 'tastegeo_composite_20261102']
    marker = subprocess.check_output(psql, input=b'SELECT marker FROM public.test_environment', env=env).decode().strip()
    assert marker == d['marker']
    assert all(sha(data / name) == digest for name, digest in inputs.items())
    (E / 'postgis-resume-live.json').write_text(json.dumps({'pid': pid, 'dataDirectory': str(data),
        'port': d['port'], 'configurationHashes': inputs, 'markerMatched': True,
        'ownedOnly': True, 'operatingDataTouched': False, 'stateRetained': True}, indent=2) + '\n')
    print('Owned retained PostGIS ready; marker and unchanged configuration verified.', flush=True)
    deadline = time.monotonic() + 14400
    while time.monotonic() < deadline and not stop.exists():
        assert (data / 'postmaster.pid').exists()
        assert int((data / 'postmaster.pid').read_text().splitlines()[0]) == pid
        time.sleep(1)
finally:
    if owned_started:
        assert int((data / 'postmaster.pid').read_text().splitlines()[0]) == pid
        result = subprocess.run([ctl, 'stop', '-w', '-t', '45', '-m', 'fast', '-D', str(data)],
                                env=env, capture_output=True)
        assert result.returncode == 0, 'Owned PostGIS stop failed; no process fallback used'
        (E / 'postgis-resume-shutdown.json').write_text(json.dumps({
            'ownedPostgisExited': True, 'stateRetained': True, 'operatingDataTouched': False}) + '\n')
