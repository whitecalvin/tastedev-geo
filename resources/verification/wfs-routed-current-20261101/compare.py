from pathlib import Path
import json,collections
E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text())
a=read(E/'reference-current.json');b=read(E/'native-current.json');assert a['pass'] and b['pass']
exclude={'beforeSha256','afterSha256','functionalPass','expectedTargets','safetyBoundary'}
pairs=[];classes=collections.Counter()
for x,y in zip(a['cases'],b['cases'],strict=True):
 assert x['case']==y['case'];name=x['case'];expected={k:v for k,v in x['result'].items() if k not in exclude};actual={k:v for k,v in y['result'].items() if k not in exclude};equal=expected==actual
 if not equal:
  group='permissionEnvelope' if name.endswith(('-reader','-anonymous')) else 'independentAtomicitySafetyLimit' if name.endswith('-independent-backends') else 'errorProfile'
  classes[group]+=1
 pairs.append({'case':name,'equal':equal,'reference':expected,'native':actual})
result={'cases':pairs,'equal':sum(c['equal'] for c in pairs),'different':sum(not c['equal'] for c in pairs),'classification':dict(classes),'scope':'Selected protocol fields and actual per-store data changes only. No whole response/payload parity; Native independent-backend request rejection is deliberate.'}
(E/'routed-selected-comparison.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({k:v for k,v in result.items() if k!='cases'}))
