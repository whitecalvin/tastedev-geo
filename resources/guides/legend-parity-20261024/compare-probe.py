from pathlib import Path
from PIL import Image
import json,base64,io,numpy as np,sys
r=Path(__file__).parent;d=json.loads((r/(sys.argv[2] if len(sys.argv)>2 else '../../guides/style-scope-20261024/final-matrix.json')).read_text(encoding='utf-8'));folder=r/sys.argv[1];rows=json.loads((folder/'results.json').read_text(encoding='utf-8'));out=[]
for row in rows:
 c=d['cases'][row['index']]
 if not row['file']:continue
 a=np.array(Image.open(folder/row['file']).convert('RGBA'));b=np.array(Image.open(io.BytesIO(base64.b64decode(c['reference']['body']))).convert('RGBA'));x={'id':c['id'],'size':list(a.shape),'referenceSize':list(b.shape),'pixels':int(np.any(a!=b,axis=2).sum()) if a.shape==b.shape else -1};out.append(x);print(x)
(folder/'comparison.json').write_text(json.dumps(out,indent=2),encoding='utf-8')
