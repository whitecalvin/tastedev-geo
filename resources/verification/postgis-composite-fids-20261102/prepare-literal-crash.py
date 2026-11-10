"""Pause a fixture UPDATE after its row change but before receipt/commit."""
from pathlib import Path
import json, os, subprocess

R = Path.cwd(); E = Path(__file__).resolve().parent
d = json.loads((E/'private/environment.json').read_text())
env = {k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))}
env['PGCLIENTENCODING'] = 'UTF8'
psql = [str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'), '-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q): return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve() == (E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment') == d['marker']
assert not (E/'literal-crash-fixture.json').exists(), 'Resume existing crash checkpoint'
assert sql('SELECT count(*) FROM composite.literal_default_assets') == '0'
result = sql("""BEGIN;
CREATE FUNCTION composite.literal_crash_pause() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW.label='crash-pending' THEN PERFORM pg_sleep(20); END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER literal_crash_pause AFTER UPDATE ON composite.literal_default_assets
FOR EACH ROW EXECUTE FUNCTION composite.literal_crash_pause();
INSERT INTO composite.literal_default_assets(tenant,label) VALUES ('중단 ,/&','crash-original') RETURNING part;
COMMIT;""")
part = next(line for line in result.splitlines() if line.isdecimal())
record = {'ownedOnly':True,'table':'composite.literal_default_assets','id':'literal_default_assets.중단 ,/&.'+part,'part':int(part),'initialLabel':'crash-original','trigger':'AFTER UPDATE pg_sleep20 only for crash-pending; no production hooks'}
(E/'literal-crash-fixture.json').write_text(json.dumps(record,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print('Owned crash fixture prepared; no product fault build or original-row changes')
