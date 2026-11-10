"""Resume only the existing marked composite fixture; never initialize a cluster."""
from pathlib import Path
import json, os, socket, subprocess, time

R = Path.cwd()
E = Path(__file__).resolve().parent
B = R / 'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
d = json.loads((E / 'private/environment.json').read_text(encoding='utf-8'))
data = (E / 'private/pgdata').resolve()
assert Path(d['data']).resolve() == data
assert data.is_dir() and not data.is_symlink() and not data.is_junction()
env = {k: v for k, v in os.environ.items() if not k.startswith(('PG', 'POSTGIS', 'TASTEGEO', 'GEOSERVER'))}
env.update(PGCLIENTENCODING='UTF8', TEMP=str(E/'private/tmp'), TMP=str(E/'private/tmp'))
status = subprocess.run([str(B/'pg_ctl.exe'), '-D', str(data), 'status'], env=env, capture_output=True)
assert status.returncode in (0, 3), 'Cannot establish owned cluster state'
started = status.returncode == 3
if started:
    if (data/'postmaster.pid').exists():
        # pg_ctl status and an OS inventory found no live postmaster. Preserve the
        # old file and let PostgreSQL itself validate/recover its stale lock.
        (E/f'pg-stale-pid-{time.time_ns()}.txt').write_bytes((data/'postmaster.pid').read_bytes())
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', d['port']))
    tls = E/'private/tls'
    options = f'-p {d["port"]} -c listen_addresses=127.0.0.1 -c data_directory={data.as_posix()} -c ssl_cert_file={(tls/"server.crt").as_posix()} -c ssl_key_file={(tls/"server.key").as_posix()}'
    with (E/f'pg-resume-{time.time_ns()}.log').open('wb') as log:
        subprocess.run([str(B/'pg_ctl.exe'), '-D', str(data), '-o', options, '-l', str(E/'private/postgres.log'), '-w', 'start'], env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
psql = [str(B/'psql.exe'), '-X', '-At', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', str(d['port']), '-U', 'life_owner', '-d', 'tastegeo_composite_20261102']
def sql(query):
    return subprocess.check_output(psql, input=query.encode('utf-8'), env=env).decode('utf-8').strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve() == data
assert sql('SELECT marker FROM public.test_environment') == d['marker']
record = {'ownedClusterVerified': True, 'startedExistingCluster': started, 'newClusterCreated': False, 'port': d['port'], 'literalRows': int(sql('SELECT count(*) FROM composite.literal_assets'))}
(E/'db-resume-20261105.json').write_text(json.dumps(record, indent=2)+'\n', encoding='utf-8')
print(json.dumps(record))
