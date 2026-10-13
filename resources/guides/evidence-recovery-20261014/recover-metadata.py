import hashlib,json,pathlib,re
from recover import REPO,SESSION,REPORT,DEST,expected
verified=DEST/'hash-verified'
records={}
def visit(value,depth=0):
    if depth>8:return
    if isinstance(value,dict):
        if value.get('gate') in ['admin-unit-final','admin-lint-final','admin-production-final','browser-sso-final','browser-lifecycle-final'] and value.get('state')=='PASS' and 'logSha256' in value: records[value['gate']]=value
        for child in value.values():visit(child,depth+1)
    elif isinstance(value,list):
        for child in value:visit(child,depth+1)
    elif isinstance(value,str):
        try:visit(json.loads(value),depth+1)
        except ValueError:
            decoder=json.JSONDecoder()
            for match in re.finditer(r'\{"gate":',value):
                try:visit(decoder.raw_decode(value[match.start():])[0],depth+1)
                except ValueError:pass
for line in SESSION.open(encoding='utf-8'):
    event=json.loads(line)
    if event.get('payload',{}).get('type') in ['custom_tool_call_output','function_call_output']:visit(event['payload'])
report=[]
def save(name,value):
    data=(json.dumps(value,ensure_ascii=False,indent=2)+'\n').encode();sha=hashlib.sha256(data).hexdigest().upper();match=expected.get(name,{}).get('sha256')==sha
    if match:(verified/name).write_bytes(data)
    report.append({'name':name,'sha256':sha,'originalBytesVerified':match});print(name,'EXACT_ORIGINAL_SHA256' if match else 'NOT_RECOVERED')
for gate,value in records.items():save(gate+'.result.json',value)
cases=json.loads((verified/'browser-sso-results.json').read_text())
for case in cases:
    if case['name'] in ['viewer login route','editor login route','admin login route']:case['actual']=False;case['pass']=False
    if case['name']=='post-logout read refusal':case['actual']=200;case['pass']=False
data=json.dumps(cases,ensure_ascii=False,indent=2).encode();sha=hashlib.sha256(data).hexdigest().upper();match=expected.get('browser-sso-before-fix.json',{}).get('sha256')==sha
if match:(verified/'browser-sso-before-fix.json').write_bytes(data)
report.append({'name':'browser-sso-before-fix.json','sha256':sha,'originalBytesVerified':match});print('browser-sso-before-fix.json','EXACT_ORIGINAL_SHA256' if match else 'NOT_RECOVERED')
(REPORT/'metadata-recovery.json').write_text(json.dumps(report,indent=2)+'\n')
