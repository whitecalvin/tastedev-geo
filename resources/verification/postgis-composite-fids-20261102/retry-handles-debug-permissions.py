"""Retry only the three socket/IdP tests denied by the initial sandbox."""
from pathlib import Path
import hashlib, json, os, re, subprocess
E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
text = (E / 'handles-server-debug.log').read_text(encoding='utf-8')
tests = sorted(['tests::disconnected_http_client_is_bounded_by_stream_deadline',
                'tests::graceful_shutdown_completes_server_task',
                'tests::jwt_bearer_tokens_sign_users_in'])
assert sorted(re.findall(r'^test (\S+) \.\.\. FAILED', text, re.M)) == tests
binary = Path(re.search(r'Running unittests src\\lib.rs \(([^\r\n]+\.exe)\)', text).group(1))
before = sha(binary)
record = E / 'handles-server-debug-permission-retry.json'
assert not record.exists()
env = {k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','PG','POSTGIS'))}
env.update(RUST_TEST_THREADS='1', TEMP=str(E/'private/tmp'), TMP=str(E/'private/tmp'), TMPDIR=str(E/'private/tmp'))
log = E / 'handles-server-debug-permission-retry.log'
with log.open('wb') as stream:
    result = subprocess.run([str(binary.resolve()), *tests, '--exact', '--test-threads=1'], env=env, stdout=stream, stderr=subprocess.STDOUT)
assert sha(binary) == before
record.write_text(json.dumps({'exit':result.returncode,'tests':tests,'binary':str(binary),'binarySha256':before,'logSha256':sha(log),'recompiled':False,'initialScope':'handles-server-debug.log'}, indent=2)+'\n')
print('Exact three-test permission retry exit='+str(result.returncode))
raise SystemExit(result.returncode)
