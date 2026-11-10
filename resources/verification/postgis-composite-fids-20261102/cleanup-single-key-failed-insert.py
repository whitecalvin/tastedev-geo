"""Restore only the inserted row left by the recorded failed WFS2 probe."""
from pathlib import Path
import hashlib, json, os, subprocess, urllib.request

E = Path(__file__).resolve().parent
record = E / 'single-key-failed-insert-cleanup.json'
assert not record.exists()
prior = json.loads((E / 'single-key-06757efc.json').read_text())
d = json.loads((E / 'private/environment.json').read_text())
n = json.loads((E / 'native-live.json').read_text())
a = json.loads((E / 'private/native/auth.json').read_text())
env = {k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))}
env['PGCLIENTENCODING'] = 'UTF8'
psql = ['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe', '-X', '-At', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', str(d['port']), '-U', 'life_owner', '-d', 'tastegeo_composite_20261102']
def sql(q): return subprocess.check_output(psql, input=q.encode(), env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve() == (E / 'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment') == d['marker']
assert sql("SELECT count(*) FROM composite.single_baseline WHERE id=9 AND label='single-created'") == '1'
assert sql('SELECT count(*) FROM composite.single_baseline') == '3'
body = b'<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" xmlns:f="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="1.1.0"><wfs:Delete typeName="f:single_baseline"><ogc:Filter><ogc:And><ogc:FeatureId fid="single_baseline.9"/><ogc:PropertyIsEqualTo><ogc:PropertyName>label</ogc:PropertyName><ogc:Literal>single-created</ogc:Literal></ogc:PropertyIsEqualTo></ogc:And></ogc:Filter></wfs:Delete></wfs:Transaction>'
# FeatureId cannot be combined with a property predicate in the legacy grammar.
# The exact row and ownership marker were checked above; no other writer uses this fixture.
body = body.replace(b'<ogc:And>', b'').replace(b'<ogc:PropertyIsEqualTo><ogc:PropertyName>label</ogc:PropertyName><ogc:Literal>single-created</ogc:Literal></ogc:PropertyIsEqualTo></ogc:And>', b'')
with urllib.request.urlopen(urllib.request.Request(n['baseUrl'] + '/ows', data=body, headers={'Authorization':'Bearer '+a['admin'], 'Content-Type':'application/xml'}), timeout=30) as response:
    raw = response.read()
assert b'<wfs:totalDeleted>1</wfs:totalDeleted>' in raw, raw.decode()
digest = hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY id)::text FROM composite.single_baseline t').encode()).hexdigest()
assert digest == prior['baselineSha256']
(E / 'single-key-failed-insert-cleanup.xml').write_bytes(raw)
record.write_text(json.dumps({'status':'PASS','ownedFixtureOnly':True,'deletedPublicFid':'single_baseline.9','baselineSha256':digest,'originalFailurePreserved':True,'historyUnmodifiedByCleanupScript':True}, indent=2)+'\n')
print('Owned failed insert removed through WFS; original two-row baseline restored')
