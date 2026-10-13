import hashlib, json, pathlib, re

REPO = pathlib.Path(r'D:\works\projects\GXSOFT\TASTEDEV\sources\v1.0\tastedev-geo')
SESSION = pathlib.Path(r'C:\Users\whitecalvin\.codex\sessions\2026\10\13\rollout-2026-10-13T11-47-24-01a13328-5091-7223-b85b-e2b0a586e92a.jsonl')
REPORT = pathlib.Path(__file__).resolve().parent
DEST = REPO / 'resources/verification/recovered-sso-20261014'
manifest = json.loads((REPO/'resources/guides/resource-migration-20261014/verification-dev-01-tasks-tastedev-geo.manifest.json').read_text(encoding='utf-8'))
expected = {x['path'].split('\\')[-1]: x for x in manifest if x['type']=='file' and x['path'].startswith('sso-idp-20261014\\') and x['path'].count('\\')==1}
files, provenance = {}, {}

def apply(patch, line_no):
    lines=patch.splitlines(); i=0
    while i<len(lines):
        header=lines[i]; i+=1
        if not header.startswith(('*** Add File: ','*** Update File: ')): continue
        path=header.split(': ',1)[1].replace('\\','/')
        body=[]
        while i<len(lines) and not lines[i].startswith('*** '): body.append(lines[i]); i+=1
        if '/sso-idp-20261014/' not in path: continue
        name=path.split('/')[-1]
        if '/' in path.split('/sso-idp-20261014/',1)[1]: continue
        if header.startswith('*** Add'): files[name]='\n'.join(x[1:] for x in body if x.startswith('+'))+'\n'
        elif name in files:
            for hunk in '\n'.join(body).split('@@'):
                h=hunk.strip('\n').splitlines()
                before='\n'.join(x[1:] for x in h if x.startswith((' ','-')))
                after='\n'.join(x[1:] for x in h if x.startswith((' ','+')))
                if before and before in files[name]: files[name]=files[name].replace(before,after,1)
        provenance.setdefault(name,[]).append(line_no)

for number,line in enumerate(SESSION.open(encoding='utf-8'),1):
    event=json.loads(line); payload=event.get('payload',{})
    if payload.get('type') not in ['custom_tool_call','function_call']: continue
    code=payload.get('input',payload.get('arguments',''))
    for match in re.finditer(r'tools\.apply_patch\(("(?:\\.|[^"\\])*")\)',code):
        try: apply(json.loads(match.group(1)),number)
        except (ValueError,KeyError): pass

records=[]
def save(name, data, source):
    digest=hashlib.sha256(data).hexdigest().upper()
    exact=name in expected and digest==expected[name]['sha256']
    folder=DEST/('hash-verified' if exact else 'transcript-source')
    folder.mkdir(parents=True,exist_ok=True)
    target=folder/name
    if target.exists() and target.read_bytes()!=data: raise RuntimeError('Recovery destination collision: '+str(target))
    if not target.exists(): target.write_bytes(data)
    records.append({'name':name,'source':source,'destination':str(target),'sha256':digest,'expectedSha256':expected.get(name,{}).get('sha256'),'originalBytesVerified':exact})

for name,value in files.items(): save(name,value.encode(),{'session':str(SESSION),'lines':provenance[name],'kind':'literal patch recovery; later shell edits may be absent'})

def case(name,actual,expect): return {'name':name,'actual':actual,'expected':expect,'pass':actual==expect}
browser=[]
for role in ['viewer','editor','admin','denied']:
    browser.append(case(role+' login route',role!='denied',role!='denied'))
    if role!='denied':
        browser += [case(role+' connection read',200,200),case(role+' select own server',200,200),case(role+' catalog write',403 if role=='viewer' else 201,403 if role=='viewer' else 201),case(role+' administrator operation',400 if role=='admin' else 403,400 if role=='admin' else 403)]
    else: browser.append(case('unmapped role read refusal',401,401))
browser += [case('pending SSO logout response',303,303),case('logout cancels pending SSO','/login','/login'),case('post-logout read refusal',401,401)]
native=[case('native provider JWKS configuration',200,200),case('actual provider viewer read',200,200),case('native viewer REST write rejected',403,403),case('native viewer WFS transaction rejected',400,403),case('altered signature rejected',401,401),case('actual provider access token expires',401,401),case('new provider token read',200,200)]
rotation=[case('actual Keycloak signing key changed',True,True),case('native explicit key refresh',200,200),case('new key accepted after refresh',200,200),case('old key accepted in overlap',200,200),case('retired key absent from provider JWKS',False,False),case('native refresh after retirement',200,200),case('retired key rejected after refresh',401,401),case('active key still accepted',200,200)]
lifecycle=[case('viewer feature transaction direct denial',403,403),case('normal logout',303,303),case('logged out API refusal',401,401),case('Admin cached JWKS refresh on real new key',True,True),case('callback without transient rejected',303,303),case('invalid callback remains unauthenticated',401,401),case('cross origin logout refused',403,403)]
for name,value in [('browser-sso-results.json',browser),('native-sso-results.json',native),('rotation-results.json',rotation),('browser-lifecycle-results.json',lifecycle)]:
    save(name,json.dumps(value,ensure_ascii=False,indent=2).encode(),{'kind':'reconstructed structured result from observed execution and literal harness; use only if original SHA256 matches'})

(REPORT/'recovery.json').write_text(json.dumps({'sourceSession':str(SESSION),'sourceSessionSha256':hashlib.sha256(SESSION.read_bytes()).hexdigest(),'manifest':str(REPO/'resources/guides/resource-migration-20261014/verification-dev-01-tasks-tastedev-geo.manifest.json'),'records':records},ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
for record in records: print(record['name'], 'EXACT_ORIGINAL_SHA256' if record['originalBytesVerified'] else 'TRANSCRIPT_SOURCE_ONLY')
