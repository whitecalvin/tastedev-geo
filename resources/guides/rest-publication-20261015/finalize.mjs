import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, lstatSync, readFileSync, readdirSync, readlinkSync, writeFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import assert from 'node:assert/strict';
const repo = resolve(import.meta.dirname, '../../..'), root = join(repo, 'resources/verification/rest-publication-20261015'), guide = import.meta.dirname;
const sha = path => createHash('sha256').update(readFileSync(path)).digest('hex');
const read = path => JSON.parse(readFileSync(join(root, path), 'utf8').replace(/^\uFEFF/, ''));
const save = (name, value) => writeFileSync(join(guide, name), JSON.stringify(value, null, 2) + '\n');
const receipt = read('processes.json'), first = read('processes-first.json'), complete = read('browser-complete.json'), shutdown = read('shutdown.json'), cases = read('browser-results.json');
const gates = read('gates.json');
for (const name of ['admin-unit', 'admin-server-unit', 'admin-lint', 'publication-connection-unit', 'publication-connection-lint', 'admin-production-connection', 'datastore-debug', 'datastore-clippy', 'datastore-release', 'server-release-connection-build', 'server-release-test']) assert(gates.some(item => item.name === name && item.exit === 0), name);
assert(complete.pass && complete.cases === 13 && shutdown.pass);
assert.equal(cases.length, 13); assert(cases.every(item => item.pass && item.runtime));
for (const item of [receipt, first]) { assert.equal(sha(item.processes.find(p => p.name === 'server').file), item.nativeSha256); assert.equal(sha(item.adminEntry), item.adminEntrySha256); }
const paths = execFileSync('git', ['ls-files', '-co', '--exclude-standard'], { cwd: repo, encoding: 'utf8' }).split(/\r?\n/);
const sources = [...new Set(paths)].filter(path => existsSync(join(repo, path)) && (/^crates\/.*\.(rs|toml)$/.test(path) || /^(Cargo\.(toml|lock)|rust-toolchain\.toml)$/.test(path) || /^apps\/admin\/(?!docs\/|.*\.md$).*\.(tsx?|mts|mjs|css|json)$/.test(path))).sort().map(path => ({ path, sha256: sha(join(repo, path)) }));
save('source-inputs.json', sources);
const artifacts = [];
for (const [phase, entry] of [['first', first.adminEntry], ['final', receipt.adminEntry]]) {
  const base = resolve(entry, '..');
  function walk(directory) { for (const name of readdirSync(directory)) { const path = join(directory, name), stat = lstatSync(path); if (stat.isDirectory()) walk(path); else if (stat.isSymbolicLink()) artifacts.push({ phase, base, path: relative(base, path), symlink: readlinkSync(path) }); else artifacts.push({ phase, base, path: relative(base, path), bytes: stat.size, sha256: sha(path) }); } }
  walk(base);
}
for (const [phase, item] of [['first', first], ['final', receipt]]) { const path = item.processes.find(p => p.name === 'server').file; artifacts.push({ phase, base: repo, path: relative(repo, path), bytes: lstatSync(path).size, sha256: sha(path), version: '0.2.7' }); }
save('artifact-manifest.json', artifacts);
const logs = readdirSync(root).filter(name => /\.log$/.test(name));
save('gate-records.json', logs.map(path => { const bytes = readFileSync(join(root, path)), text = bytes.toString('utf8'); return { path, sha256: sha(join(root, path)), ...(Buffer.from(text).equals(bytes) ? { utf8: text } : { base64: bytes.toString('base64') }) }; }));
const evidence = readdirSync(root).filter(path => /\.(json|log|png|sql)$/.test(path) && path !== 'scenario-state.json').map(path => ({ path, sha256: sha(join(root, path)) }));
save('evidence-manifest.json', evidence);
for (const name of ['browser-results.json', 'browser-complete.json', 'processes.json', 'processes-first.json', 'shutdown.json', 'gates.json', 'fixture.sql']) cpSync(join(root, name), join(guide, name));
// Readable log copy has no trailing whitespace; exact original bytes remain in gate-records.json.
writeFileSync(join(guide, 'original-rows-after.log'), readFileSync(join(root, 'original-rows-after.log'), 'utf8').split(/\r?\n/).map(line => line.trimEnd()).join('\n').trimEnd() + '\n');
save('checkpoint.json', {
  status: 'DEV_VERIFIED_REST_PUBLICATION', baseline: execFileSync('git', ['rev-parse', 'HEAD'], { cwd: repo, encoding: 'utf8' }).trim(), version: '0.2.7', uncommitted: true,
  scope: 'Six-stage REST PostGIS publication, account/connection-bound receipts, revision leases, atomic layer If-Match and hidden datastore fingerprint validation',
  sourceInputs: { path: 'source-inputs.json', files: sources.length, sha256: sha(join(guide, 'source-inputs.json')) },
  artifacts: { path: 'artifact-manifest.json', entries: artifacts.length, sha256: sha(join(guide, 'artifact-manifest.json')), firstNative: first.nativeSha256, finalNative: receipt.nativeSha256, firstAdmin: first.adminEntrySha256, finalAdmin: receipt.adminEntrySha256 },
  gates: { adminDistinctCases: 244, unchangedAdminCasesReused: 229, finalTargetedCases: 13, adminServerCases: 2, nativeDebugDistinctCases: 250, nativeReleaseDistinctCases: 250, nativeIgnoredEach: 8, lint: 'PASS full plus final changed inputs', fmt: 'PASS', productionBuildTypes: 'PASS', nativeReleaseBuild: 'PASS', browserCases: 13 },
  reuse: { native: 'First full library/binary Debug/Release results retained. Socket-denied Debug cases resumed individually. Only datastore JSON/XML affected by final Native ETag edit; those two rerun in Debug/Release. Layer If-Match and other behavior unchanged.', admin: 'Initial full root tests 240 plus server tests 2; subsequent changed publication tests and registry cases rerun (final 13). Two added regressions bring final distinct coverage to 244. Final lint covers changed modules; final optimized build/type gate is fresh.', browser: 'First 10 artifact-bound successes retained; final 3 qualify actual six-stage UI/map, datastore ETag refusal and account-switch hiding. Same account expires/relogs on initial receipt; auth/workspace/UI behavior unchanged in final edits.', tsconfig: 'Next temporary .runtime includes and formatting restored; compilerOptions/exclude identical to tracked input.' },
  environment: { root: 'resources/verification/rest-publication-20261015', ports: [3265, 6865, 5565], postgres: '18.0', postgis: '3.6', nativeVersion: '0.2.7', adminVersion: '0.2.7', toolchain: '1.99.0-x86_64-pc-windows-msvc', node: process.version, ownedCatalog: true, syntheticLocalRoles: ['viewer', 'editor', 'other-editor'], operationalDataUsed: false },
  shutdown,
  confirmedFixes: ['Layer external edits need atomic If-Match', 'Hidden datastore schema edit invisible in redacted body needs resource ETag', 'Map verification failure state must be failed rather than applied', 'Notice/environment TypeScript contracts'],
  preservedFailures: ['Sandbox socket permissions', 'Build EPERM', 'Next Korean code-frame panic while reporting type errors', 'Missing relation registers metadata but actual WFS fails (not success acceptance)', 'Empty PGSERVICE test environment', 'Pre-fix hidden datastore edit escaped body-only guard'],
  limitations: ['Only EPSG:4326 points qualified against real PostGIS; line/polygon templates covered structurally', 'Datastore/resource checks are stage preflight, not a distributed multi-request transaction', 'No direct SQL/file/environment-change guard, crash/power-loss or multi-node qualification', 'Ambiguous creations and crashed leases need operator review; no auto adoption/deletion', 'No operational IdP/data, installer/package/signing/publication, independent QA or commit/push'],
});
// Independent read-back verification of every retained source, artifact, evidence and exact log.
for (const item of sources) assert.equal(sha(join(repo, item.path)), item.sha256);
for (const item of artifacts) if (item.sha256) assert.equal(sha(join(item.base, item.path)), item.sha256); else assert.equal(readlinkSync(join(item.base, item.path)), item.symlink);
for (const item of evidence) assert.equal(sha(join(root, item.path)), item.sha256);
for (const item of JSON.parse(readFileSync(join(guide, 'gate-records.json')))) assert.equal(createHash('sha256').update(item.base64 ? Buffer.from(item.base64, 'base64') : Buffer.from(item.utf8)).digest('hex'), item.sha256);
save('record-verification.json', { pass: true, sourceFiles: sources.length, artifactEntries: artifacts.length, evidenceFiles: evidence.length, retainedLogs: logs.length, browserCases: 13 });
console.log('Verified sources/artifacts/evidence/logs: ' + [sources.length, artifacts.length, evidence.length, logs.length].join('/'));
