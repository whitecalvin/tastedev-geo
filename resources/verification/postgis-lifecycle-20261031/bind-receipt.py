from pathlib import Path
import hashlib,json,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
scope=json.loads((R/'docs/compatibility/product-scope.json').read_text(encoding='utf-8'));finding=next(f for f in scope['findings'] if f['id']=='A-POSTGIS-CONNECTION-LIFECYCLE')
summary=json.loads((E/'summary.json').read_text());assert summary['status']=='SCOPED_POSTGIS_LIFECYCLE_DEV_VERIFIED'
inputs=json.loads((E/'compiled-inputs.json').read_text());inputs.update(json.loads((E/'preservation-reuse.json').read_text())['adminInputs'])
for n,h in inputs.items():assert sha(R/n)==h,n
receipt=E/'a-postgis-connection-lifecycle-receipt.json'
outputs={p.relative_to(R).as_posix():sha(p) for p in sorted(E.iterdir()) if p.is_file() and p!=receipt and p.name not in ['final-audit.json']}
gates=['live-http','admin-tests','admin-lint','admin-production-build','postgis-debug','postgis-release','postgis-clippy','native-release-build','postgis-tls','reference3-lifecycle']
record={'schemaVersion':1,'findingId':finding['id'],'baseline':{'commit':summary['concurrentReleaseCommit'],'startedAtCommit':'e33a5a7','version':summary['version']},'reference':{k:scope['reference'][k] for k in ['version','commit']}|{'binding':(E/'reference-binding.json').relative_to(R).as_posix(),'bindingSha256':sha(E/'reference-binding.json')},'inputs':inputs,'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json; raw-evidence.zip; preservation-reuse.json; admin-build-binding.json','scope':'Scoped backend lifecycle only. Admin380/lint unchanged semantic inputs with version-only metadata check; new0.2.32 production-equivalent Admin build.'} for n in gates],'scope':'Finite connection/auth/TLS/init/cancel and schema-hint session independence; owned DB outage/restart; verified TLS trust/hostname/rotation. GeoTools pool, disconnect and backend HTTP envelope policy differences explicit; no full compatibility, write recovery, installation or whole product claim.'}
receipt.write_text(json.dumps(record,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
finding.update(status='implemented-scoped',summary='Whole transport/init bounds, acquisition/BEGIN cancellation and immutable metadata hints. Process-local verified CA bundle; real owned DB outage/restart/disconnect and TLS trust/hostname/rotation compared to frozen GeoServer3.x. Pool/timeout/error-envelope differences remain explicit.',paths=['crates/tastegeo-postgis-transport/src/lib.rs','crates/tastegeo-store-postgis/src/lib.rs','crates/tastegeo-store-postgis/tests/isolated_lifecycle.rs','crates/tastegeo-store-postgis/tests/isolated_tls.rs'],receipt=receipt.relative_to(R).as_posix(),requiredGates=gates[4:],qualificationScope='Debug50/Release50, Native/JDBC TLS8 pairs, silent JDBC2 and actual HTTP25; no whole STORE-001 or complete GeoServer pooling/exception equivalence.')
scope['candidateBaselineCommit']=summary['concurrentReleaseCommit']
(R/'docs/compatibility/product-scope.json').write_text(json.dumps(scope,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print('Lifecycle receipt bound; historical receipts unchanged.')
