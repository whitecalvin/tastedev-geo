const fs = require('node:fs');
const path = require('node:path');
const { createRequire } = require('node:module');
const root = path.resolve(__dirname, '../../..');
const localRequire = createRequire(path.join(root, 'apps/admin/package.json'));
const semver = localRequire('semver');
const input = JSON.parse(fs.readFileSync(path.join(__dirname, 'rust-advisory-candidates.json'), 'utf8'));
const findings = [], skipped = [], informational = [];
for (const item of input.matches) {
  const meta = item.advisory.advisory;
  if (meta.informational) { informational.push(item); continue; }
  const ranges = item.advisory.versions ?? {};
  const good = [...(ranges.patched ?? []), ...(ranges.unaffected ?? [])];
  const normalized = good.map(range => range.replaceAll(',', ' '));
  if (normalized.some(range => !semver.validRange(range))) { skipped.push(item); continue; }
  if (!normalized.some(range => semver.satisfies(item.version, range, { includePrerelease: true }))) findings.push(item);
}
const result = { scope: 'Offline cached RustSec screening only; npm semver range evaluator is not cargo-audit', scanned: input.scanned, findings, informational, skipped, parseErrors: input.errors };
fs.writeFileSync(path.join(__dirname, 'rust-offline-screening.json'), JSON.stringify(result, null, 2));
console.log(JSON.stringify({ findings: findings.map(x => ({ id: x.advisory.advisory.id, package: x.package, version: x.version, patched: x.advisory.versions?.patched })), informational: informational.length, skipped: skipped.length }));
