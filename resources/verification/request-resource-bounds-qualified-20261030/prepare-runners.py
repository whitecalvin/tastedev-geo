from pathlib import Path

root = Path.cwd()
old = root / 'resources/verification/catalog-visibility-qualified-20261030'
out = root / 'resources/verification/request-resource-bounds-20261030'
for name in ['prior-contract-revalidation.mjs', 'prior-auth-store-revalidation.mjs', 'prior-connection-revalidation.mjs']:
    text = (old / ('auth-' + name)).read_text(encoding='utf-8-sig')
    text = text.replace("'catalog-visibility-20261030'", "'request-resource-bounds-20261030'")
    text = text.replace('apps/admin/.runtime/catalog-visibility-20261030/standalone', 'apps/admin/.runtime/request-resource-bounds-20261030/standalone')
    if name == 'prior-contract-revalidation.mjs':
        text = text.replace('const events=[];', 'const events=[]; let upstreamAttempts=0;')
        text = text.replace('proxy=createServer(async(q,s)=>{try{', 'proxy=createServer(async(q,s)=>{upstreamAttempts++;try{')
        anchor = '  result.pass=true;\n }'
        assert anchor in text
        text = text.replace(anchor, (out / 'bounds-cases.mjs').read_text(encoding='utf-8') + '\n' + anchor)
        text = text.replace(" writeFileSync(join(root,run+'-results.json')", " result.nativeSha256=createHash('sha256').update(readFileSync(nativeExe)).digest('hex'); result.adminBuildId=readFileSync(join(repo,'apps/admin/.runtime/request-resource-bounds-20261030/BUILD_ID'),'utf8').trim();\n writeFileSync(join(root,run+'-results.json')")
    (out / name).write_bytes(text.encode())
