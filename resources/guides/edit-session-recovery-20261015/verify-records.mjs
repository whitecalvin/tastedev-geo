import { createHash } from 'node:crypto';
import { readFileSync, existsSync, writeFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import assert from 'node:assert/strict';

const repo = resolve(import.meta.dirname, '../../..');
const guide = import.meta.dirname, root = join(repo, 'resources/verification/edit-session-recovery-20261015');
const sha = file => createHash('sha256').update(readFileSync(file)).digest('hex');
const json = file => JSON.parse(readFileSync(file, 'utf8').replace(/^\uFEFF/, ''));
const inputs = json(join(guide, 'source-inputs.json'));
for (const record of inputs) assert.equal(sha(join(repo, record.path)), record.sha256, 'Source drift: ' + record.path);
const manifest = json(join(guide, 'evidence-manifest.json'));
for (const record of manifest) assert.equal(sha(join(root, record.path)), record.sha256, 'Evidence drift: ' + record.path);
for (const record of json(join(guide, 'artifact-manifests.json'))) {
  assert.equal(sha(join(guide, record.manifest)), record.sha256);
  for (const file of json(join(guide, record.manifest))) if (file.sha256) assert.equal(sha(join(repo, record.base, file.path)), file.sha256, 'Artifact drift: ' + file.path);
}
assert(json(join(guide, 'shutdown.json')).pass);
assert.equal(json(join(guide, 'browser-results.json')).length, 10);
assert.equal(json(join(guide, 'followup-results.json')).length, 6);
const preservedLogs = ['admin-test.log', 'admin-test-resume.log', 'admin-test-resume-remaining.log', 'admin-server-test.log', 'edit-owner-final-test.log', 'workspace-tabs-final-test.log', 'admin-lint-discard.log', 'admin-production-build-final.log'];
const receipts = preservedLogs.map(path => ({ path, sha256: sha(join(root, path)), utf8: readFileSync(join(root, path), 'utf8') }));
writeFileSync(join(guide, 'gate-records.json'), JSON.stringify(receipts, null, 2));
// Check local Markdown targets in the new result and task records. Historical documentation links remain historical.
for (const name of ['RESULT.ko.md', 'TASK.md']) for (const match of readFileSync(join(guide, name), 'utf8').matchAll(/\]\(([^)]+)\)/g)) {
  assert(existsSync(resolve(guide, match[1])), 'Missing link: ' + match[1]);
}
for (const name of readdirSync(guide).filter(name => /\.(md|mjs|ps1)$/.test(name))) assert(!/[\t ]+\r?$/m.test(readFileSync(join(guide, name), 'utf8')), 'Trailing whitespace: ' + name);
writeFileSync(join(root, 'record-verification.json'), JSON.stringify({ pass: true, sourceInputs: inputs.length, evidenceFiles: manifest.length, artifactManifests: 2, gateReceipts: receipts.length, localResultLinks: true }, null, 2));
console.log(`PASS: ${inputs.length} sources, ${manifest.length} evidence files, both artifact trees, ${receipts.length} retained gate receipts`);
