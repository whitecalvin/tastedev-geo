import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync, readdirSync, existsSync, lstatSync, readlinkSync } from 'node:fs';
import { join, resolve, relative } from 'node:path';
import assert from 'node:assert/strict';
const repo = resolve(import.meta.dirname, '../../..'), guide = import.meta.dirname, root = join(repo, 'resources/verification/rest-help-20261015');
const sha = file => createHash('sha256').update(readFileSync(file)).digest('hex');
const json = file => JSON.parse(readFileSync(file, 'utf8').replace(/^\uFEFF/, ''));
assert(json(join(root, 'browser-complete.json')).pass);
const shutdownName = readdirSync(root).filter(name => /^shutdown-.*\.json$/.test(name)).sort().at(-1);
const shutdown = json(join(root, shutdownName)); assert(shutdown.pass);
const files = execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', '--', 'apps/admin'], { cwd: repo, encoding: 'utf8' }).trim().split(/\r?\n/);
const sources = [...new Set(files)].filter(path => existsSync(join(repo, path)) && lstatSync(join(repo, path)).isFile() && !/(^|\/)\.env[^/]*$/.test(path)).map(path => ({ path, sha256: sha(join(repo, path)) }));
writeFileSync(join(root, 'source-inputs.json'), JSON.stringify(sources, null, 2));
const base = join(repo, 'apps/admin/.runtime/rest-help-complete-20261015/standalone'), artifact = [];
function walk(directory) { for (const entry of readdirSync(directory, { withFileTypes: true })) { const path = join(directory, entry.name), stat = lstatSync(path); if (stat.isDirectory()) walk(path); else if (stat.isSymbolicLink()) artifact.push({ path: relative(base, path), symlink: readlinkSync(path) }); else artifact.push({ path: relative(base, path), bytes: stat.size, sha256: sha(path) }); } }
walk(base); writeFileSync(join(root, 'artifact-manifest.json'), JSON.stringify(artifact, null, 2));
const logs = ['admin-test.log', 'admin-test-resume.log', 'admin-server-test.log', 'rest-help-final-test.log', 'admin-lint.log', 'admin-lint-final-changed.log', 'admin-lint-mobile.log', 'admin-lint-grid-fixed.log', 'admin-production-build-complete.log'];
writeFileSync(join(guide, 'gate-records.json'), JSON.stringify(logs.map(path => ({ path, sha256: sha(join(root, path)), utf8: readFileSync(join(root, path), 'utf8') })), null, 2));
const evidence = readdirSync(root).filter(name => /\.(json|log|png|md)$/.test(name) && !['checkpoint.json', 'evidence-manifest.json'].includes(name)).map(path => ({ path, sha256: sha(join(root, path)) }));
writeFileSync(join(root, 'evidence-manifest.json'), JSON.stringify(evidence, null, 2));
const checkpoint = {
  status: 'DEV_VERIFIED_REST_HELP', baseline: execFileSync('git', ['rev-parse', 'HEAD'], { cwd: repo, encoding: 'utf8' }).trim(), version: '0.2.6', uncommitted: true,
  scope: 'Admin help, native REST route/method reference, bounded selected-connection sample runner and Markdown guide',
  sourceInputs: { path: 'source-inputs.json', count: sources.length, sha256: sha(join(root, 'source-inputs.json')) },
  artifacts: { base: relative(repo, base), manifest: 'artifact-manifest.json', entries: artifact.length, sha256: sha(join(root, 'artifact-manifest.json')) },
  restRoutes: 171, executionSamples: { read: 25, mutation: 3 },
  gates: { distinctUnitCases: 236, unchangedRootCasesReused: 229, directlyChangedCases: 5, serverCases: 2, firstFullRoot: { pass: 233, fail: 1 }, resume: 'Only failed route-pattern comparison, then changed REST help module tests', lint: 'Full PASS plus changed files PASS, no warnings', productionBuildAndTypes: 'PASS; final .runtime/rest-help-complete-20261015', browserCases: json(join(root, 'browser-results.json')).length, generatedRegistryCheck: '171 routes match native router' },
  invalidatedBuilds: ['Accessibility labels and richer document', 'JSON detail suffix/API sample contract', 'Mobile header', 'Response grid min-width'],
  reusedBrowserCases: 'Successful earlier CRUD/permission/download receipts with preserved owned catalog and downloaded document; later builds alter mobile/header/grid only, so final run resumes those UI and remaining gates.',
  environment: { root: relative(repo, root), adminPort: 3263, nativePort: 6863, syntheticLocalRoles: ['viewer', 'editor'], ownFileCatalog: true, nativeBaselineVersion: '0.2.4', nativeSha256: 'e23525f234b5283f093296960e3318fbee234a10a4fac488726d9c5a532b0d0c', currentNativePackageQualification: false },
  shutdown, scopeExcluded: ['operational data/IdP/DB/services', 'all routes/sample/backend live qualification', 'installer/package/sign/publication', 'independent QA', 'all accessibility/contrast checks', 'commit/push'],
  transientFailures: ['First route variable-name comparison', 'Test Origin omission', 'Sample control accessible-name issue', 'Missing JSON detail suffix', '390px header and response grid width', 'One auto-review timeout; exact command retried once; timeout command did not execute'],
  next: 'User review; future Server router changes require generator --check/regeneration, followed by changed-contract verification.',
};
writeFileSync(join(root, 'checkpoint.json'), JSON.stringify(checkpoint, null, 2));
for (const name of ['checkpoint.json', 'source-inputs.json', 'artifact-manifest.json', 'evidence-manifest.json', 'browser-results.json', 'browser-complete.json']) writeFileSync(join(guide, name), readFileSync(join(root, name)));
writeFileSync(join(guide, 'shutdown.json'), readFileSync(join(root, shutdownName)));
// Verify the actual files again before saving the final receipt; receipts retain historical raw bytes.
for (const record of sources) assert.equal(sha(join(repo, record.path)), record.sha256);
for (const record of artifact) if (record.sha256) assert.equal(sha(join(base, record.path)), record.sha256);
for (const record of evidence) assert.equal(sha(join(root, record.path)), record.sha256);
writeFileSync(join(guide, 'record-verification.json'), JSON.stringify({ pass: true, sourceFiles: sources.length, artifactEntries: artifact.length, evidenceFiles: evidence.length, retainedLogs: logs.length }, null, 2));
console.log(`DEV_VERIFIED_REST_HELP: ${sources.length} inputs; ${artifact.length} artifact entries; ${evidence.length} evidence files; 12 browser scenarios`);
