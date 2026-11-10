"""Resume the three failed network gates without repeating the 284 passing tests."""
from pathlib import Path
import hashlib, json, os, subprocess, time

R = Path.cwd()
E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
gate = json.loads((E/'server-debug-gate.json').read_text())
assert gate['exit'] == 101 and not gate['changedDuringGate']
for name, digest in gate['inputs'].items():
    assert sha(R/name) == digest, name
binary = R/'target/release-gate/debug/deps/tastegeo_server-ee63e53721bd0ce4.exe'
assert binary.is_file()
command = [str(binary),'--exact','tests::disconnected_http_client_is_bounded_by_stream_deadline','tests::graceful_shutdown_completes_server_task','tests::jwt_bearer_tokens_sign_users_in','--test-threads=1']
log = E/'server-debug-network-retry.log'
assert not log.exists(), 'Preserve prior retry before resuming'
env = {k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','PG','POSTGIS'))}
env.update(TEMP=str(E/'private/tmp'),TMP=str(E/'private/tmp'),TMPDIR=str(E/'private/tmp'),RUST_TEST_THREADS='1')
start = time.monotonic()
with log.open('wb') as output:
    result = subprocess.run(command,env=env,stdout=output,stderr=subprocess.STDOUT)
assert all(sha(R/name)==digest for name,digest in gate['inputs'].items())
record = {'exit':result.returncode,'seconds':round(time.monotonic()-start,2),'command':command,'binarySha256':sha(binary),'parentGateSha256':sha(E/'server-debug-gate.json'),'logSha256':sha(log),'previousPassedNotRepeated':284,'scope':'Only the three failed loopback network tests; no compilation or packaging'}
(E/'server-debug-network-retry.json').write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8',newline='\n')
print(json.dumps(record))
raise SystemExit(result.returncode)
