from pathlib import Path

root = Path.cwd()
out = root / 'resources/verification/response-resource-bounds-20261030'
old = root / 'resources/verification/request-resource-bounds-20261030'
for name in ['prior-contract-revalidation.mjs','prior-auth-store-revalidation.mjs','prior-connection-revalidation.mjs','browser-regression.mjs']:
    s = (old / name).read_text(encoding='utf-8-sig')
    s = s.replace('request-resource-bounds-20261030','response-resource-bounds-20261030')
    if name == 'prior-contract-revalidation.mjs':
        anchor = "try{\n const nativeExe="
        assert anchor in s
        s = s.replace(anchor,(out / 'response-fixtures.mjs').read_text(encoding='utf-8') + '\n' + anchor,1)
        s = s.replace('upstreamAttempts++;try{','upstreamAttempts++;try{if(await responseFixture(q,s))return;',1)
        anchor = 'events.push({method:q.method,path:q.url,status:response.status});'
        assert anchor in s
        s = s.replace(anchor,"if(responseProbe.kind==='commit-overflow'&&q.method==='POST'&&q.url.startsWith('/rest/namespaces')){assert.equal(response.status,201);await response.arrayBuffer();s.writeHead(201,{'content-type':'application/json'});await sendFixture(s,16*1024*1024+1,32);return;}"+anchor,1)
        anchor = '  result.pass=true;\n }'
        assert anchor in s
        s = s.replace(anchor,(out / 'response-cases.mjs').read_text(encoding='utf-8') + '\n' + anchor,1)
        s = s.replace('}finally{for(const p of children.reverse())',"}finally{if(outputBrowser)await outputBrowser.close();for(const p of children.reverse())")
    (out / name).write_bytes(s.encode())
