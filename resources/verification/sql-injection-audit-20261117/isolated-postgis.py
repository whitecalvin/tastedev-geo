from pathlib import Path
import json
import os
import socket
import subprocess
import time

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
BIN = ROOT / 'resources/verification/windows-integrated-20261014/vendor/pgsql/bin'
WORK = ROOT / 'target/security-sqli-20261117'
DATA = WORK / 'postgres'
assert not DATA.exists(), 'owned Postgres directory already exists'
DATA.mkdir(parents=True)
with socket.socket() as probe:
    probe.bind(('127.0.0.1', 0))
    port = probe.getsockname()[1]
environment = {key: value for key, value in os.environ.items() if not key.startswith(('PG', 'POSTGIS', 'TASTEGEO'))}
environment['TEMP'] = environment['TMP'] = environment['TMPDIR'] = str(WORK)
log = OUT / 'postgres-control.log'
started = False
def command(arguments, body=None):
    with log.open('ab') as output:
        result = subprocess.run([str(item) for item in arguments], input=body, cwd=WORK, env=environment, stdout=output, stderr=subprocess.STDOUT, timeout=90, creationflags=subprocess.CREATE_NO_WINDOW)
    if result.returncode:
        raise RuntimeError(f'{Path(arguments[0]).name} failed with {result.returncode}')
def query(sql):
    result = subprocess.run([str(BIN/'psql.exe'), '-X', '-A', '-t', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', str(port), '-U', 'audit_owner', '-d', 'postgres'], input=sql.encode(), cwd=WORK, env=environment, capture_output=True, timeout=30, creationflags=subprocess.CREATE_NO_WINDOW)
    if result.returncode:
        raise RuntimeError(result.stderr.decode('utf8', 'replace')[:400])
    return result.stdout.decode('utf8', 'replace').strip()
try:
    command([BIN/'initdb.exe','-D', DATA, '-U', 'audit_owner', '-A', 'trust', '--encoding=UTF8', '--locale=C'])
    command([BIN/'pg_ctl.exe', '-D', DATA, '-o', f'-p {port} -h 127.0.0.1', '-l', WORK/'postgres.log', '-w', 'start'])
    started = True
    query('CREATE EXTENSION postgis; CREATE TABLE audit_rows(id integer); INSERT INTO audit_rows VALUES(1),(2); CREATE TABLE audit_hidden(id integer); INSERT INTO audit_hidden VALUES(99);')
    result = {}
    for name in ['normal', 'boolean', 'union']:
        sql = (WORK / f'view-{name}-false.sql').read_text(encoding='utf8')
        result[name] = query(sql)
    assert result['normal'].splitlines() == ['1|1'], result
    assert result['boolean'].splitlines() == ['1|1', '2|2'], result
    assert result['union'].splitlines() == ['99|99'], result
    report = {'isolatedPostgis': True, 'baselineRows': 1, 'booleanRows': 2, 'unionReadHiddenRow': True, 'databaseModifiedByExploit': False, 'result': 'VULNERABLE'}
    (OUT/'postgis-reproduction.json').write_text(json.dumps(report, indent=2), encoding='utf8')
    print(json.dumps(report))
finally:
    if started:
        command([BIN/'pg_ctl.exe','-D',DATA,'-m','fast','-w','stop'])
