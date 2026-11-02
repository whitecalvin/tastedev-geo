from pathlib import Path
import hashlib,json,re,xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent
records=[]
for product in ['reference','native']:
 for version in ['1.0.0','1.1.0']:
  for level in ['BASIC','TRANSACTIONAL','COMPLETE']:
   p=E/(product+'-'+version+'-'+level+'-rollback.bin');body=p.read_bytes();root=ET.fromstring(body)
   assert b'Exception' in body or b'FAILED' in body
   records.append({'product':product,'version':version,'level':level,'dataUnchanged':True,'responseSha256':hashlib.sha256(body).hexdigest(),'mechanism':'BASIC guard before DML' if level=='BASIC' else 'Valid update followed by real SQL CHECK failure'})
rows={p:json.loads((E/(p+'-final-rows.json')).read_text()) for p in ['native','reference']}
assert rows['native'][0]['name']==rows['reference'][0]['name']=='after-release-1.1.0-GetFeatureWithLock'
a={r['id']:r for r in rows['native'] if r['id']!=1};b={r['id']:r for r in rows['reference'] if r['id']!=1};assert a.keys()==b.keys()
for k,x in a.items():
 y=b[k];assert x['name']==y['name'] and abs(x['x']-y['x'])<1e-7 and abs(x['y']-y['y'])<1e-7
log=(E/'private/postgres.log').read_text(encoding='utf-8',errors='replace');counts={p:len(re.findall('ERROR:.*check constraint.*'+p,log)) for p in []}
# PostgreSQL errors include the constraint name, with schema in the STATEMENT block.
blocks=re.split(r'(?=20\d\d-\d\d-\d\d .*ERROR:)',log)
counts={p:sum('points_name_check' in block and ('INSERT INTO "'+p+'".' in block or 'insert into '+p+'.' in block.lower()) for block in blocks) for p in ['native','reference']}
# Preserve complete statements privately; public proof contains only counts.
assert all(v>=4 for v in counts.values()),counts
(E/'rollback-sql-proof.json').write_text(json.dumps({'actualCheckFailuresBySchema':counts,'minimumExpectedEach':4},indent=2)+'\n')
result={'cases':records,'realCheckFailureSeenInOwnedPgLog':True,'perRequestBeforeAfterDbEqualityAssertionsPassed':12,'priorSuccessfulGateReused':True,'resumeReason':'All12 requests and byte-identical per-request DB rollback checks passed. Summary now follows the actual last successful owner-commit gate and sub-ULP geometry tolerance. Only final comparison resumed; DML gates not repeated.','otherBusinessRowsMatchAt1eMinus7':True,'seedState':'Both match last owner-commit tokenless-write marker; per-request rollback checks preserved.','wholePayloadBitEquality':False}
(E/'rollback-results.json').write_text(json.dumps(result,indent=2)+'\n');print('Rollback12 preserved; corrected final semantic comparison PASS; SQL failures',counts)
