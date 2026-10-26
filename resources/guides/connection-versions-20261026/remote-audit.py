import pathlib,hashlib,json
old=pathlib.Path('/mnt/data/build/tastegeo-tab-connections-20261026/reference-data')
new=pathlib.Path('/mnt/data/build/tastegeo-connection-versions-20261026/reference-data')
files=[p for p in old.rglob('*') if p.is_file() and not any(x in p.relative_to(old).parts for x in ['logs','gwc'])]
diff=[]
for p in files:
 q=new/p.relative_to(old)
 if not q.is_file() or hashlib.sha256(p.read_bytes()).digest()!=hashlib.sha256(q.read_bytes()).digest():diff.append(str(p.relative_to(old)))
print(json.dumps({'compared':len(files),'unchanged':len(files)-len(diff),'different':diff}))
