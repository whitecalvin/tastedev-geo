"""Exact named producer body checks; changed producers need separately measured evidence."""
from pathlib import Path
import hashlib,json,re
R=Path.cwd();E=Path(__file__).resolve().parent
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
old=json.loads((E/'artifact-205c31cfbb0bcc62c4b267e055f71d2515c7b573fefce5f7387bf35b73b87739.json').read_text());now=json.loads((E/'artifact.json').read_text())
# Skip comments/literals when finding braces; tokenization is only a source-body locator.
tokens=re.compile(r"//[^\n]*|/\*.*?\*/|(?:b?r)(#{0,16})\".*?\"\1|b?\"(?:\\.|[^\"\\])*\"|'(?:\\.|[^'\\\n])'|[{}]",re.S)
def function(text,name):
 found=list(re.finditer(r'(?m)^(?:pub(?:\([^)]*\))? )?(?:async )?fn '+re.escape(name)+r'(?=[<(])',text));assert len(found)==1,(name,len(found));start=found[0].start();depth=0;opened=False
 for token in tokens.finditer(text,found[0].end()):
  if token.group()=='{':depth+=1;opened=True
  elif token.group()=='}':
   depth-=1
   if opened and depth==0:return text[start:token.end()]
 raise AssertionError('Unclosed producer '+name)
proof={'historicalNative':old['sha256'],'currentNative':now['sha256'],'wholeFeatureComplete':False,'unchangedCompleteFiles':{},'functionBodies':{},'changedProducerEvidence':{'UseExisting empty text':'empty-key-source-delta.json + use-existing-empty-c7fe1b38.json','Implicit core history':'core-profile-production-delta.json + single-key-c7fe1b38.json','GML CRS/geometry parsing and output':'gml-axis-qualification-20261106.json + gml-fixed-23cae3f1.json'}}
files=['crates/tastegeo-server/src/edit_operations.rs','crates/tastegeo-server/src/recovery_catalog.rs','crates/tastegeo-server/src/recovery_set.rs','crates/tastegeo-store-postgis/src/edit_receipts.rs','crates/tastegeo-store-postgis/src/recovery_manifest.rs','crates/tastegeo-store-postgis/src/recovery_sets.rs','crates/tastegeo-store-postgis/src/generated_identity.rs','crates/tastegeo-lock-postgis/src/lib.rs','crates/tastegeo-datastore-api/src/lib.rs','crates/tastegeo-datastore-api/src/route_visibility.rs','crates/tastegeo-catalog/src/lib.rs']
for name in files:
 assert old['source'][name]==now['source'][name]==sha(R/name),name
 proof['unchangedCompleteFiles'][name]=sha(R/name)
sets=[('crates/tastegeo-server/src/lib.rs',E/'core-profile-original-server.rs',['rest_create_data_store','rest_update_data_store','rest_create_feature_type','rest_update_feature_type','rest_delete_feature_type','rest_layer','rest_update_layer','rest_delete_layer']),('crates/tastegeo-store-postgis/src/lib.rs',E/'postgis-before-empty-key.rs',['discover_named_relation','plan_update','plan_delete','predicate_sql','identity_value','execute_insert','commit_transaction']),('crates/tastegeo-wfs/src/lib.rs',E/'gml-axis-before/crates/tastegeo-wfs/src/lib.rs',['parse_feature_ids','feature_id_type_name','validate_feature_id','normalize_resource_ids','public_feature_id','store_public_feature_id','materialize_transaction_feature_id','validate_insert_identity','inserted_identifiers_fit','transaction_response_for_version','execute_transaction_versioned_with_locks'])]
for name,before,names in sets:
 assert sha(before)==old['source'][name],name
 current=Path(name).read_text();prior=before.read_text();proof['functionBodies'][name]={}
 for fn in names:
  a,b=function(prior,fn),function(current,fn);assert a==b,(name,fn,'producer changed; do not reuse')
  proof['functionBodies'][name][fn]=hashlib.sha256(b.encode()).hexdigest()
proof['status']='PASS_SOURCE_SCOPED_REUSE';(E/'b-producer-scope-audit-20261106.json').write_text(json.dumps(proof,indent=2)+'\n',encoding='utf-8',newline='\n');print(json.dumps({'status':proof['status'],'unchangedCompleteFiles':len(files),'unchangedFunctions':sum(map(len,proof['functionBodies'].values()))}))
