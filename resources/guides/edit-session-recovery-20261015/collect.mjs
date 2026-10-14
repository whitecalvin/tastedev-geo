import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve, relative } from 'node:path';

const repo = resolve(import.meta.dirname, '../../..');
const root = join(repo, 'resources/verification/edit-session-recovery-20261015');
const sha = file => createHash('sha256').update(readFileSync(file)).digest('hex');
const head = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: repo, encoding: 'utf8' }).trim();
const tracked = execFileSync('git', ['ls-files', '--', 'apps/admin', 'crates', 'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml'], { cwd: repo, encoding: 'utf8' }).trim().split(/\r?\n/);
const added = ['apps/admin/components/edit-session.tsx', 'apps/admin/lib/auth/draft-owner.ts', 'apps/admin/lib/edit-storage.ts', 'apps/admin/app/api/auth/identity/route.ts', 'apps/admin/tests/edit-owner.test.ts'];
const sources = [...new Set([...tracked, ...added])].filter(path => existsSync(join(repo, path)) && !/(^|\/)\.env[^/]*$/.test(path) && statSync(join(repo, path)).isFile()).map(path => ({ path, sha256: sha(join(repo, path)) }));
writeFileSync(join(root, 'source-inputs.json'), JSON.stringify(sources, null, 2));
const evidence = readdirSync(root).filter(name => /\.(log|png|json)$/.test(name) && !['checkpoint.json', 'evidence-manifest.json'].includes(name)).map(name => ({ path: name, sha256: sha(join(root, name)) }));
writeFileSync(join(root, 'evidence-manifest.json'), JSON.stringify(evidence, null, 2));
const complete = ['browser-complete.json', 'followup-complete.json', 'shutdown.json'].every(name => existsSync(join(root, name)) && JSON.parse(readFileSync(join(root, name), 'utf8').replace(/^\uFEFF/, '')).pass);
const checkpoint = {
  status: complete ? 'DEV_VERIFIED_EDIT_SESSION_RECOVERY' : 'IN_PROGRESS', sourceHead: head, version: '0.2.5', sourceManifest: 'source-inputs.json', sourceManifestSha256: sha(join(root, 'source-inputs.json')),
  scope: 'Admin account-scoped pending/raw attribute drafts, RP expiry/relogin, restored WFS conflict',
  preservedExistingChanges: { modifiedGitignore: true, stagedBrandingDeletions: 126 },
  gates: {
    adminUnit: { complete: true, distinctCases: 231, validatedExistingClientCases: 226, reusedClientCases: 222, transitiveWorkspaceTabCasesRerun: 4, updatedOwnerCases: 3, serverTests: 2, firstRun: { pass: 221, fail: 7, reason: 'Sandbox temp rename EPERM' }, resume: { failedCasesOnly: 7, passed: 7, temp: 'owned resources tmp' }, ownerLog: 'edit-owner-final-test.log', tabLog: 'workspace-tabs-final-test.log', configuration: 'Node has no distinct Debug/Release unit compilation; production browser tests cover optimized client output' },
    lint: { pass: true, log: 'admin-lint-discard.log', warnings: 0 },
    types: { pass: true, log: 'admin-typecheck.log', productionBuildIncludesUpdatedTypes: true },
    productionBuild: { pass: true, log: 'admin-production-build-final.log', initialFailure: 'Sandbox mkdir EPERM', primaryBuild: 'apps/admin/.runtime/edit-session-20261015', finalBuild: 'apps/admin/.runtime/edit-session-final-20261015', finalInvalidationReason: 'Explicit raw-field discard behavior changed; first output preserved', generatedTsconfigChangeReverted: 'Only include paths/formatting; compiler options identical' },
    browser: { pass: !!complete, primaryScenarios: 10, finalSupplementalScenarios: 6, actualExpirySeconds: JSON.parse(readFileSync(join(root, 'browser-results.json'))).find(one => one.elapsedSeconds)?.elapsedSeconds,
      primarySourceManifest: 'primary-source-inputs.json', primaryReuseBoundary: 'Only raw-field discard helper/calls/button changed after primary verification; owner identity, persistence, expiry and transaction owner guard unchanged. Supplementary final build verifies raw restore/conflict/discard and live account-change UI.' },
  },
  reuse: existsSync(join(root, 'artifact-reuse.json')) ? JSON.parse(readFileSync(join(root, 'artifact-reuse.json'))) : null,
  finalArtifacts: existsSync(join(root, 'final-artifacts.json')) ? JSON.parse(readFileSync(join(root, 'final-artifacts.json'))) : null,
  compiledArtifactManifests: existsSync(join(root, 'artifact-manifests.json')) ? JSON.parse(readFileSync(join(root, 'artifact-manifests.json'))) : null,
  nativeSourceCheck: 'Runtime crates unchanged against 5e3e179; Cargo.toml/Cargo.lock differences only 0.2.4 to 0.2.5 package metadata, service-host source changed but not used by direct runtime. Reused binary is explicitly 0.2.4, not qualified 0.2.5 Server package.',
  shutdown: complete ? JSON.parse(readFileSync(join(root, 'shutdown.json'), 'utf8').replace(/^\uFEFF/, '')) : null,
  environment: { ownedRoot: relative(repo, root), ports: { admin: 3261, server: 6861, postgis: 5561, idp: 8561, idpManagement: 8562 }, rpTtlSeconds: 300, newPostgisCluster: true, newKeycloakRealm: 'tastegeo-draft' },
  excluded: ['operational data/services/IdP', 'installer or package generation/testing', 'browser/profile restart durability', 'independent QA', 'provider-wide logout', 'release/signing/publication', 'commit/push'],
  limits: ['Drafts live in this browser tab sessionStorage, per authenticated user and connection/page; this is UI account isolation, not encryption or isolation from a person controlling the browser profile/devtools.', 'Unowned legacy drafts are preserved but never adopted.', 'Storage quota/200000-character per-value failure warns; persisted recovery is not guaranteed when storage fails.', 'Account-change detection on focus/visibility/15-second poll and before save; server also checks owner on scoped requests.', 'The owned editing fixture lacks a WMS default style; map/legend styling errors in captures are excluded from map-rendering qualification. OL feature editing and actual DB writes are verified.'],
};
writeFileSync(join(root, 'checkpoint.json'), JSON.stringify(checkpoint, null, 2));
console.log(`${checkpoint.status}; ${sources.length} source inputs; ${evidence.length} evidence files`);
