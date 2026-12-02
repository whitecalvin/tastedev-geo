import concurrent.futures
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
env = os.environ.copy()
env['PATH'] = 'C:/Program Files/Git/mingw64/bin;' + env['PATH']

def run(job):
    name, command, cwd = job
    try:
        result = subprocess.run(command, cwd=ROOT / cwd, env=env, capture_output=True, timeout=180)
        (OUT / (name + '.json')).write_bytes(result.stdout)
        (OUT / (name + '.stderr.log')).write_bytes(result.stderr)
        return dict(gate=name, exit=result.returncode, bytes=len(result.stdout), stderr=result.stderr.decode(errors='replace')[:800])
    except Exception as error:
        return dict(gate=name, error=str(error))

jobs = [
    ('cargo-audit', ['C:/Users/whitecalvin/.cargo/bin/cargo-audit.exe', 'audit', '--json'], '.'),
    ('npm-audit', ['cmd', '/d', '/c', 'npm audit --json --ignore-scripts'], 'apps/admin'),
]
results = list(concurrent.futures.ThreadPoolExecutor(2).map(run, jobs))
(OUT / 'dependency-gates.json').write_text(json.dumps(results, indent=2), encoding='utf8')
print(json.dumps(results))
