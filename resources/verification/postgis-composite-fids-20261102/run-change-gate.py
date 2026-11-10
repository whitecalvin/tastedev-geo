from pathlib import Path
import hashlib, json, os, re, subprocess, sys, time

R = Path.cwd()
E = Path(__file__).resolve().parent
mode = sys.argv[1]
if mode in ('order-server-debug','order-server-release','identity-live-debug','identity-live-release','release-build') and (E/'literal-lock-adapter-pending').exists():
    print('PAUSED: identified PostGIS lock FID policy must be corrected before current server gates',flush=True)
    sys.exit(3)
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
packages = ['tastegeo-datastore-api', 'tastegeo-store-postgis', 'tastegeo-wfs', 'tastegeo-server']
all_packages = [arg for name in packages for arg in ['-p', name]]
commands = {
    'shared-postgis-phase-clippy': ['cargo','clippy','--workspace','--all-targets','--all-features','--','-D','warnings'],
    'shared-postgis-phase-debug': ['cargo','test','--workspace','--no-fail-fast'],
    'shared-postgis-phase-release': ['cargo','test','--release','--workspace','--no-fail-fast'],
    'shared-postgis-fixture-clippy': ['cargo','clippy','-p','tastegeo-server','--test','shared_postgis_assembly','--','-D','warnings'],
    'shared-postgis-clippy': ['cargo','clippy','-p','tastegeo-store-postgis','-p','tastegeo-server','--all-targets','--all-features','--','-D','warnings'],
    'shared-postgis-store-debug': ['cargo','test','-p','tastegeo-store-postgis'],
    'shared-postgis-store-release': ['cargo','test','--release','-p','tastegeo-store-postgis'],
    'identity-live-shared-postgis-debug': ['cargo','test','-p','tastegeo-store-postgis','--test','isolated_scoped_catalog','--','--ignored','--exact','scoped_catalog_keeps_schema_key_order_aliases_and_cross_schema_rollback','--nocapture'],
    'identity-live-shared-postgis-release': ['cargo','test','--release','-p','tastegeo-store-postgis','--test','isolated_scoped_catalog','--','--ignored','--exact','scoped_catalog_keeps_schema_key_order_aliases_and_cross_schema_rollback','--nocapture'],
    'identity-live-shared-postgis-server-debug': ['cargo', 'test', '-p', 'tastegeo-server', '--test', 'shared_postgis_assembly', '--', '--ignored', '--exact', 'same_secret_schemas_share_atomic_backend_and_bad_descriptor_preserves_individual_reads', '--nocapture'],
    'identity-live-shared-postgis-server-release': ['cargo', 'test', '--release', '-p', 'tastegeo-server', '--test', 'shared_postgis_assembly', '--', '--ignored', '--exact', 'same_secret_schemas_share_atomic_backend_and_bad_descriptor_preserves_individual_reads', '--nocapture'],
    'shared-postgis-server-debug': ['cargo','test','-p','tastegeo-server'],
    'shared-postgis-server-release': ['cargo','test','--release','-p','tastegeo-server','--lib','postgis'],
    'targeted-edit-clippy': ['cargo','clippy','-p','tastegeo-server','--all-targets','--all-features','--','-D','warnings'],
    'targeted-edit-debug': ['cargo','test','-p','tastegeo-server'],
    'targeted-edit-release': ['cargo','test','--release','-p','tastegeo-server','--lib','edit_operations::tests'],
    'legacy-feature-id-clippy': ['cargo','clippy','-p','tastegeo-wfs','--all-targets','--all-features','--','-D','warnings'],
    'legacy-feature-id-debug': ['cargo','test','-p','tastegeo-wfs'],
    'legacy-feature-id-release': ['cargo','test','--release','-p','tastegeo-wfs','--lib'],
    'unicode-identifiers-clippy': ['cargo','clippy','-p','tastegeo-store-postgis','--all-targets','--all-features','--','-D','warnings'],
    'unicode-identifiers-debug': ['cargo','test','-p','tastegeo-store-postgis'],
    'unicode-identifiers-release': ['cargo','test','--release','-p','tastegeo-store-postgis'],
    'identity-live-unicode-debug': ['cargo','test','-p','tastegeo-store-postgis','--test','isolated_unicode_identifiers','--','--ignored','--exact','unicode_key_discovery_crud_and_rollback_preserve_order_and_rows','--nocapture'],
    'identity-live-unicode-release': ['cargo','test','--release','-p','tastegeo-store-postgis','--test','isolated_unicode_identifiers','--','--ignored','--exact','unicode_key_discovery_crud_and_rollback_preserve_order_and_rows','--nocapture'],
    "global-layers-preconditions-release": ["cargo", "test", "--release", "-p", "tastegeo-server", "--lib", "catalog_draft_concurrency"],
    "global-layers-focused": ["cargo", "test", "-p", "tastegeo-server", "--lib", "global_layer_mutations_tests"],
    "global-layers-debug": ["cargo", "test", "-p", "tastegeo-server"],
    "global-layers-release": ["cargo", "test", "--release", "-p", "tastegeo-server", "--lib", "global_layer_mutations_tests"],
    "global-layers-clippy": ["cargo", "clippy", "-p", "tastegeo-server", "--all-targets", "--all-features", "--", "-D", "warnings"],
    'stored-query-clippy': ['cargo', 'clippy', '-p', 'tastegeo-wfs', '-p', 'tastegeo-server', '-p', 'tastegeo-store-postgis', '--all-targets', '--all-features', '--', '-D', 'warnings'],
    'stored-query-wfs-debug': ['cargo', 'test', '-p', 'tastegeo-wfs'],
    'stored-query-server-debug': ['cargo', 'test', '-p', 'tastegeo-server'],
    'stored-query-wfs-release': ['cargo', 'test', '--release', '-p', 'tastegeo-wfs'],
    'stored-query-server-release': ['cargo', 'test', '--release', '-p', 'tastegeo-server', '--lib', 'wfs'],
    'handles-debug-resource-id': ['cargo','test','-p','tastegeo-server','--test','resource_id_profiles'],
    'identity-live-handles-debug': ['cargo','test','-p','tastegeo-store-postgis','--test','isolated_composite','--','--ignored','--exact','isolated_transaction_reply_budget_rolls_back_all_three_protocols','--nocapture'],
    'identity-live-handles-release': ['cargo','test','--release','-p','tastegeo-store-postgis','--test','isolated_composite','--','--ignored','--exact','isolated_transaction_reply_budget_rolls_back_all_three_protocols','--nocapture'],
    'handles-server-debug': ['cargo','test','-p','tastegeo-server'],
    'handles-server-release': ['cargo','test','--release','-p','tastegeo-server','wfs'],
    'handles-wfs-debug': ['cargo','test','-p','tastegeo-wfs'],
    'handles-wfs-release': ['cargo','test','--release','-p','tastegeo-wfs'],
    'handles-clippy': ['cargo','clippy','-p','tastegeo-wfs','-p','tastegeo-server','-p','tastegeo-store-postgis','--all-targets','--all-features','--','-D','warnings'],
    'gml-axis-filter-debug': ['cargo','test','-p','tastegeo-filter','--lib'],
    'gml-axis-filter-release': ['cargo','test','--release','-p','tastegeo-filter','--lib'],
    'gml-axis-debug-wfs-retry': ['cargo','test','-p','tastegeo-wfs','--lib'],
    'gml-axis-debug': ['cargo','test','--workspace','--no-fail-fast'],
    'gml-axis-release': ['cargo','test','--release','-p','tastegeo-crs','-p','tastegeo-filter','-p','tastegeo-wfs','--no-fail-fast'],
    'gml-axis-clippy': ['cargo','clippy','--workspace','--all-targets','--all-features','--','-D','warnings'],
    'core-profile-phase-other-release': ['cargo','test','--release','--workspace','--exclude','tastegeo-server','--no-fail-fast'],
    'core-profile-debug-other-targets': ['cargo','test','-p','tastegeo-server','--bins','--test','resource_id_profiles'],
    'core-profile-debug-docs': ['cargo','test','-p','tastegeo-server','--doc'],
    'core-profile-debug-regression': ['cargo','test','-p','tastegeo-server','--lib','tests::wfs20_core_key_reuse_preserves_live_identity_without_implicit_history','--','--exact'],
    'core-profile-server-release': ['cargo','test','--release','-p','tastegeo-server'],
    'core-profile-clippy': ['cargo','clippy','-p','tastegeo-server','--all-targets','--all-features','--','-D','warnings'],
    'empty-key-postgis-debug': ['cargo','test','-p','tastegeo-store-postgis'],
    'empty-key-postgis-release': ['cargo','test','--release','-p','tastegeo-store-postgis'],
    'empty-key-clippy': ['cargo','clippy','-p','tastegeo-store-postgis','-p','tastegeo-server','--all-targets','--all-features','--','-D','warnings'],
    'composite-phase-debug': ['cargo','test','--workspace','--no-fail-fast'],
    'composite-phase-release': ['cargo','test','--release','--workspace','--no-fail-fast'],
    'identity-live-resource-id-debug': ['cargo','test','-p','tastegeo-server','--test','resource_id_profiles','--','--ignored','--nocapture'],
    'identity-live-resource-id-release': ['cargo','test','--release','-p','tastegeo-server','--test','resource_id_profiles','--','--ignored','--nocapture'],
    'resource-id-clippy': ['cargo','clippy','-p','tastegeo-server','--lib','--test','resource_id_profiles','--all-features','--','-D','warnings'],
    'literal-lock-debug': ['cargo','test','-p','tastegeo-lock-postgis'],
    'literal-lock-release': ['cargo','test','--release','-p','tastegeo-lock-postgis'],
    'literal-lock-clippy': ['cargo','clippy','-p','tastegeo-lock-postgis','-p','tastegeo-server','--all-targets','--all-features','--','-D','warnings'],
    'literal-debug': ['cargo','test','-p','tastegeo-datastore-api','-p','tastegeo-filter','-p','tastegeo-store-postgis','-p','tastegeo-wfs'],
    'order-clippy': ['cargo','clippy','-p','tastegeo-wfs','-p','tastegeo-server','--all-targets','--all-features','--','-D','warnings'],
    'order-server-debug': ['cargo','test','-p','tastegeo-server','wfs'],
    'order-server-release': ['cargo','test','--release','-p','tastegeo-server','wfs'],
    'visibility-debug': ['cargo','test','--workspace','--no-fail-fast'],
    'visibility-release': ['cargo','test','--release','-p','tastegeo-datastore-api','-p','tastegeo-catalog','-p','tastegeo-store-postgis','-p','tastegeo-wfs'],
    'visibility-server-datastore-release': ['cargo','test','--release','-p','tastegeo-server','datastore'],
    'visibility-server-postgis-release': ['cargo','test','--release','-p','tastegeo-server','postgis'],
    'identity-live-visibility-debug': ['cargo','test','-p','tastegeo-store-postgis','--test','isolated_composite','--','--ignored','--exact','isolated_composite_visibility_preserves_shared_atomic_identity','--nocapture'],
    'identity-live-visibility-release': ['cargo','test','--release','-p','tastegeo-store-postgis','--test','isolated_composite','--','--ignored','--exact','isolated_composite_visibility_preserves_shared_atomic_identity','--nocapture'],
    'boundary-debug': ['cargo','test','-p','tastegeo-store-postgis','-p','tastegeo-wfs'],
    'boundary-release': ['cargo','test','--release','-p','tastegeo-store-postgis','-p','tastegeo-wfs'],
    'identity-live-boundary-debug': ['cargo','test','-p','tastegeo-store-postgis','--test','isolated_composite','--','--ignored','--exact','isolated_unqueryable_identity_aborts_insert_and_public_prefix_overflow_rolls_back','--nocapture'],
    'identity-live-boundary-release': ['cargo','test','--release','-p','tastegeo-store-postgis','--test','isolated_composite','--','--ignored','--exact','isolated_unqueryable_identity_aborts_insert_and_public_prefix_overflow_rolls_back','--nocapture'],
    'identity-postgis-debug': ['cargo','test','-p','tastegeo-store-postgis'],
    'identity-postgis-release': ['cargo','test','--release','-p','tastegeo-store-postgis'],
    'identity-debug': ['cargo','test','-p','tastegeo-datastore-api','-p','tastegeo-store-postgis','-p','tastegeo-wfs'],
    'identity-live-debug': ['cargo','test','-p','tastegeo-store-postgis','--test','isolated_composite','--','--ignored','--exact','isolated_generated_and_provided_composite_identities','--nocapture'],
    'identity-live-release': ['cargo','test','--release','-p','tastegeo-store-postgis','--test','isolated_composite','--','--ignored','--exact','isolated_generated_and_provided_composite_identities','--nocapture'],
    'identity-release': ['cargo','test','--release','-p','tastegeo-datastore-api','-p','tastegeo-store-postgis','-p','tastegeo-wfs'],
    'live-debug': ['cargo', 'test', '-p', 'tastegeo-store-postgis', '--test', 'isolated_composite', '--', '--ignored', '--exact', 'isolated_composite_identity_mutation_and_rollback', '--nocapture'],
    'wfs-debug': ['cargo', 'test', '-p', 'tastegeo-wfs'],
    'wfs-release': ['cargo', 'test', '--release', '-p', 'tastegeo-wfs'],
    'server-debug': ['cargo', 'test', '-p', 'tastegeo-server'],
    'clippy': ['cargo', 'clippy', *all_packages, '--all-targets', '--all-features', '--', '-D', 'warnings'],
    'release-tests': ['cargo', 'test', '--release', *all_packages],
    'decimal-release-core': ['cargo', 'test', '--release', '-p', 'tastegeo-datastore-api', '-p', 'tastegeo-filter', '-p', 'tastegeo-store-postgis', '-p', 'tastegeo-wfs'],
    'decimal-typed-float-release': ['cargo', 'test', '--release', '-p', 'tastegeo-store-postgis', '--lib', 'tests::decimal_literals_bind_as_the_declared_float_type_in_comparisons_and_ranges', '--', '--exact'],
    'decimal-clippy': ['cargo', 'clippy', '--workspace', '--all-targets', '--all-features', '--', '-D', 'warnings'],
    'live-release': ['cargo', 'test', '--release', '-p', 'tastegeo-store-postgis', '--test', 'isolated_composite', '--', '--ignored', '--exact', 'isolated_composite_identity_mutation_and_rollback', '--nocapture'],
    'release-build': ['cargo', 'build', '--release', '-p', 'tastegeo-server', '--bin', 'tastegeo-server'],
}
names = subprocess.check_output(['git', 'ls-files', '--cached', '--others', '--exclude-standard', '--', 'crates', 'resources/vendor', 'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml'], text=True).splitlines()
inputs = {n: sha(R/n) for n in sorted(set(names)) if (R/n).is_file()}
env = {k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO', 'GEOSERVER', 'PG', 'POSTGIS'))}
env.update(CARGO_TARGET_DIR='target/release-gate', CARGO_BUILD_JOBS='1', RUST_TEST_THREADS='1')
compiler_tmp = R/'target/release-gate/tmp'
compiler_tmp.mkdir(parents=True, exist_ok=True)
env.update(TEMP=str(compiler_tmp), TMP=str(compiler_tmp), TMPDIR=str(compiler_tmp))
if (mode.startswith('live-') or mode.startswith('identity-live-')):
    d = json.loads((E/'private/environment.json').read_text())
    env.update(TASTEGEO_COMPOSITE_TEST_URL=d['compositeUrl'], TASTEGEO_COMPOSITE_MARKER=d['marker'])
if mode.startswith('identity-live-unicode-'):
    fixture = json.loads((E/'private/unicode-key-fixture.json').read_text(encoding='utf-8'))
    assert fixture['marker'] == d['marker']
    env['TASTEGEO_UNICODE_KEY_SCHEMA'] = fixture['schema']
if mode.startswith('identity-live-shared-postgis-'):
    fixture = json.loads((E/'private/unicode-key-fixture.json').read_text(encoding='utf-8'))
    control = json.loads((E/'shared-postgis-schema-fixture.json').read_text())
    assert fixture['marker'] == d['marker'] and control['status'] == 'READY_RETAINED_CONTROL_RELATION'
    env.update(POSTGIS_URL=d['compositeUrl'], TASTEGEO_UNICODE_KEY_SCHEMA=fixture['schema'], TASTEGEO_SHARED_SCHEMA_TAG=control['tag'], TASTEGEO_SHARED_SCHEMA_GENERATION=d['generation'])
    for name in ['private/environment.json', 'private/unicode-key-fixture.json', 'shared-postgis-schema-fixture.json']:
        inputs[(E/name).relative_to(R).as_posix()] = sha(E/name)
record_path = E/(mode+'-gate.json')
log = E/(mode+'.log')
if record_path.exists():
    old = json.loads(record_path.read_text())
    if old['exit'] == 0 and old['inputs'] == inputs and log.is_file() and sha(log) == old['logSha256']:
        print(mode+' unchanged-input successful gate reused', flush=True)
        sys.exit(0)
if log.exists():
    attempt = mode+'-attempt-'+str(time.time_ns())
    log.rename(E/(attempt+'.log'))
    if record_path.exists():
        record_path.rename(E/(attempt+'-gate.json'))
start = time.monotonic()
with log.open('wb') as stream:
    result = subprocess.run(commands[mode], env=env, stdout=stream, stderr=subprocess.STDOUT)
after = {n: sha(R/n) for n in inputs}
record = {'mode':mode, 'command':commands[mode], 'exit':result.returncode, 'seconds':round(time.monotonic()-start,2),
          'inputs':inputs, 'changedDuringGate':[n for n in inputs if after[n] != inputs[n]], 'logSha256':sha(log),
          'environment':{'target':'target/release-gate','jobs':1,'testThreads':1,'productionEnvironmentRemoved':True,'compilerTemporaryDirectory':str(compiler_tmp.relative_to(R)),'ownedDatabase':(mode.startswith('live-') or mode.startswith('identity-live-'))}}
if result.returncode == 0:
    matches = re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored', log.read_text(encoding='utf-8'))
    record.update(passed=sum(int(m[0]) for m in matches), ignored=sum(int(m[2]) for m in matches))
minimum = {'shared-postgis-phase-debug': 1245, 'shared-postgis-phase-release': 1245, 'identity-live-shared-postgis-server-debug': 1, 'identity-live-shared-postgis-server-release': 1, 'shared-postgis-store-debug': 41, 'shared-postgis-store-release': 41, 'shared-postgis-server-debug': 320, 'shared-postgis-server-release': 4, 'identity-live-shared-postgis-debug': 1, 'identity-live-shared-postgis-release': 1, 'targeted-edit-debug': 317, 'targeted-edit-release': 5, 'legacy-feature-id-debug': 146, 'legacy-feature-id-release': 146, 'identity-live-unicode-debug': 1, 'identity-live-unicode-release': 1, 'global-layers-release': 6, 'global-layers-preconditions-release': 4, 'global-layers-focused': 6}.get(mode)
if minimum is not None:
    record['minimumExpectedTests'] = minimum
    if record.get('passed', 0) < minimum and result.returncode == 0:
        record['commandExit'] = result.returncode
        record['exit'] = 1
        record['coverageFailure'] = 'Test filter did not execute the intended scoped cases'
record_path.write_text(json.dumps(record, indent=2)+'\n', encoding='utf-8', newline='\n')
print(json.dumps({k:v for k,v in record.items() if k != 'inputs'}), flush=True)
sys.exit(record['exit'] or bool(record['changedDuringGate']))
