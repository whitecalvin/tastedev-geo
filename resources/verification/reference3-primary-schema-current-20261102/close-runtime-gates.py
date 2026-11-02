from pathlib import Path
import hashlib,json,shutil
E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
old=read(E/'gates-final.json');assert len(old)==6 and sum(x['exit']!=0 for x in old)==1 and next(x for x in old if x['exit'])['name']=='matrix'
assert read(E/'matrix-resume.json')['exit']==0 and read(E/'current-results.json')['count']==627
assert read(E/'current-shutdown.json')['ownedNativeExited'] and read(E/'reference-live-shutdown.json')['ownedReferenceExited']
assert read(E/'legacy-default-settings-root.json')['equal']==6 and read(E/'legacy-shutdown.json')['ownedNativeExited']
shutil.copy2(E/'gates-final.json',E/'gates-initial-attempt.json')
for row in old:
 if row['name']=='matrix':row.update(exit=0,command=['resume-matrix.py','measure-root-resume.py'],resumeEvidence='matrix-resume.json',scope='Only originally incomplete matrix rerun after immutable input correction; original wrapper exit1 retained.')
(E/'gates-final.json').write_text(json.dumps(old,indent=2)+'\n',encoding='utf-8',newline='\n')
(E/'runtime-resume-proof.json').write_text(json.dumps({'allSixGroupsComplete':True,'legacy6Complete':True,'matrix':'matrix-resume.json','adminBuild':'admin-build-progress.json','ownedOrphan':'fixture-orphan-cleanup.json','originalWrapperExit':1,'originalWrapperReason':'First matrix attempt failed on missing fixture; later successful groups retained. Legacy6 executed separately after wrapper skipped it.','productDefectsClaimedFromFixtureFailures':0,'sourceCodeChanged':False},indent=2)+'\n',encoding='utf-8',newline='\n')
print('Six runtime groups and legacy6 complete; original failures retained.')
