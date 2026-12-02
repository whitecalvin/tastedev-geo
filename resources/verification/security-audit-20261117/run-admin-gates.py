from pathlib import Path
import hashlib
import json
import os
import secrets
import shutil
import subprocess
import time

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
SOURCE = ROOT / 'apps/admin'
BUILD = ROOT / 'target/admin-three-gaps'
assert BUILD.is_dir() and (BUILD / 'node_modules').is_dir()
names = subprocess.check_output(['git', 'ls-files', '-z', 'apps/admin'], cwd=ROOT).decode().split('\0')
names += ['apps/admin/tests/connection-secret-binding.test.ts']
inputs = {}
for name in sorted(set(filter(None, names))):
    source = ROOT / name
    relative = source.relative_to(SOURCE)
    if relative.name.startswith('.env') or not source.is_file():
        continue
    inputs[name] = hashlib.sha256(source.read_bytes()).hexdigest()
    dest = BUILD / relative
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, dest)
(OUT / 'admin-inputs.json').write_text(json.dumps(inputs, indent=2), encoding='utf8')
env = {k: v for k, v in os.environ.items() if not k.startswith(('TASTEGEO', 'GEOSERVER', 'POSTGIS', 'PG'))}
env.update(NEXT_TELEMETRY_DISABLED='1', TASTEGEO_BASE_URL='http://127.0.0.1:9', TASTEGEO_AUTH_MODE='none', TASTEGEO_ADMIN_USERNAME='security_fixture', TASTEGEO_ADMIN_PASSWORD_HASH='pbkdf2-sha256:310000:synthetic:synthetic', TASTEGEO_ADMIN_SESSION_SECRET=secrets.token_hex(32))
gates = [
 ('test', ['node', '--import', 'tsx', '--test', *map(str, (BUILD / 'tests').glob('*.test.ts'))]),
 ('server-test', ['node', '--conditions=react-server', '--import', 'tsx', '--test', *map(str, (BUILD / 'tests/server').glob('*.test.ts'))]),
 ('lint', ['node', 'node_modules/eslint/bin/eslint.js', '.', '--ignore-pattern', '.runtime', '--ignore-pattern', '.next', '--ignore-pattern', '.next-verify', '--ignore-pattern', '.next-e2e', '--ignore-pattern', 'test-results', '--ignore-pattern', 'playwright-report']),
 ('production-build', ['node', 'node_modules/next/dist/bin/next', 'build', '--webpack']),
]
records = []
for name, command in gates:
    assert all(hashlib.sha256((ROOT / n).read_bytes()).hexdigest() == digest for n, digest in inputs.items()), 'Source inputs changed'
    log = OUT / (name + '.log')
    started = time.time()
    with log.open('wb') as stream:
        result = subprocess.run(command, cwd=BUILD, env=env, stdout=stream, stderr=subprocess.STDOUT)
    records.append(dict(gate=name, exit=result.returncode, seconds=round(time.time() - started, 3), log=log.name, sha256=hashlib.sha256(log.read_bytes()).hexdigest()))
    (OUT / 'admin-gates.json').write_text(json.dumps(records, indent=2), encoding='utf8')
    print(json.dumps(records[-1]), flush=True)
    if result.returncode:
        raise SystemExit(result.returncode)
(OUT / 'admin-build.json').write_text(json.dumps(dict(buildId=(BUILD / '.next/BUILD_ID').read_text().strip(), location=str(BUILD / '.next'), inputs='admin-inputs.json'), indent=2), encoding='utf8')
