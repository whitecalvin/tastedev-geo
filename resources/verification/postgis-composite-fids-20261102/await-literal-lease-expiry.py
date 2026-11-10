"""Observe natural expiry; never rewrite tokens or clocks."""
from pathlib import Path
import json,os,subprocess,time
E=Path(__file__).resolve().parent
d=json.loads((E/'private/environment.json').read_text())
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
query="SELECT count(*) FROM edit_locks.qa_features WHERE type_name LIKE '%literal_default_assets%' AND expires_at>clock_timestamp()"
before=int(sql(query));assert before==1, 'No live fixture lease; no before-expiry claim'
start=time.monotonic();print('Verified live fixture lease; observing natural expiry without mutation',flush=True)
while time.monotonic()-start<125:
    if sql(query)=='0':break
    time.sleep(1)
else:raise RuntimeError('Fixture lease did not expire on its requested clock')
record={'liveLeaseObservedBefore':before,'liveLeaseAfter':0,'secondsObserved':round(time.monotonic()-start,2),'clockOrExpiryRewritten':False,'next':'Retry exact browser intent with same key; ensure only one physical update'}
(E/'literal-lock-natural-expiry.json').write_text(json.dumps(record,indent=2)+'\n')
print('Fixture lease naturally expired; original operation key can now be retried',flush=True)
