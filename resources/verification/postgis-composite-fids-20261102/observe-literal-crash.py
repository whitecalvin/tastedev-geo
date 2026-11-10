"""Kill only the immutable owned Native after observing a real pending UPDATE."""
from pathlib import Path
import hashlib, json, os, subprocess, time, uuid

R=Path.cwd(); E=Path(__file__).resolve().parent
d=json.loads((E/'private/environment.json').read_text())
fixture=json.loads((E/'literal-crash-fixture.json').read_text(encoding='utf-8'))
live=json.loads((E/'native-live.json').read_text()); artifact=json.loads((E/'artifact.json').read_text())
assert not (E/'literal-crash-observation.json').exists(), 'Resume recorded crash instead'
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=[str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
exe=(R/artifact['path']).resolve()
assert hashlib.sha256(exe.read_bytes()).hexdigest()==artifact['sha256']==live['nativeSha256']
ps='C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
actual=subprocess.check_output([ps,'-NoProfile','-Command',f"(Get-CimInstance Win32_Process -Filter 'ProcessId={live['pid']}').ExecutablePath"],text=True).strip()
assert Path(actual).resolve()==exe
key=str(uuid.uuid4());(E/'literal-crash-key.json').write_text(json.dumps({'key':key})+'\n')
print('Owned crash observer ready; waiting for the marked fixture UPDATE',flush=True)
deadline=time.monotonic()+45
while time.monotonic()<deadline:
    pending=sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND usename='store_app' AND state='active' AND wait_event='PgSleep' AND query ILIKE '%UPDATE%literal_default_assets%'")
    if pending=='1':break
    time.sleep(.2)
else:raise RuntimeError('No pending fixture UPDATE; Native was not stopped')
part=fixture['part']
before=json.loads(sql(f"SELECT json_build_object('label',label,'xmin',xmin::text) FROM composite.literal_default_assets WHERE part={part}"))
assert before['label']=='crash-original'
receipts=int(sql(f"SELECT count(*) FROM tastegeo_edit.operations WHERE key='{key}'"));assert receipts==0
reservations=int(sql("SELECT count(*) FROM edit_locks.qa_mutations WHERE type_name LIKE '%literal_default_assets%'"));assert reservations==1
# The verified PID is the only termination target. No tree-wide or name-wide kill.
subprocess.run([ps,'-NoProfile','-Command',f"$p=Get-CimInstance Win32_Process -Filter 'ProcessId={live['pid']}'; if ($p.ExecutablePath -ne '{exe}') {{ throw 'Owned executable changed' }}; Stop-Process -Id {live['pid']} -Force -ErrorAction Stop"],check=True,capture_output=True)
deadline=time.monotonic()+10
while time.monotonic()<deadline:
    if sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND usename='store_app' AND wait_event='PgSleep'")=='0':break
    time.sleep(.2)
after=json.loads(sql(f"SELECT json_build_object('label',label,'xmin',xmin::text) FROM composite.literal_default_assets WHERE part={part}"))
assert before==after
assert sql(f"SELECT count(*) FROM tastegeo_edit.operations WHERE key='{key}'")=='0'
record={'nativeSha256':artifact['sha256'],'killedOwnedPid':live['pid'],'key':key,'pendingAfterRowUpdateObserved':True,'committedReceiptsBefore':receipts,'mutationReservationsBefore':reservations,'before':before,'after':after,'rowAndReceiptRolledBackTogether':True,'next':'Restart same Native; retry same intent after existing mutation lease expires; retain original key'}
(E/'literal-crash-observation.json').write_text(json.dumps(record,indent=2)+'\n')
print('Owned Native interrupted after row update: row version unchanged and no committed receipt',flush=True)
