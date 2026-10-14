import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, lstatSync, readlinkSync, writeFileSync } from 'node:fs';
import { join, resolve, relative } from 'node:path';
const repo = resolve(import.meta.dirname, '../../..');
const root = join(repo, 'resources/verification/edit-session-recovery-20261015');
const sha = file => createHash('sha256').update(readFileSync(file)).digest('hex');
const records = [];
for (const [name, folder] of [['primary', 'edit-session-20261015'], ['final', 'edit-session-final-20261015']]) {
  const base = join(repo, 'apps/admin/.runtime', folder, 'standalone'), files = [];
  function walk(directory) {
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      const path = join(directory, entry.name), stat = lstatSync(path);
      if (stat.isSymbolicLink()) files.push({ path: relative(base, path), symlink: readlinkSync(path) });
      else if (stat.isDirectory()) walk(path);
      else if (stat.isFile()) files.push({ path: relative(base, path), bytes: stat.size, sha256: sha(path) });
    }
  }
  if (!existsSync(base)) throw Error('Missing owned build: ' + name);
  walk(base);
  const manifest = `${name}-artifact-manifest.json`;
  writeFileSync(join(root, manifest), JSON.stringify(files, null, 2));
  records.push({ name, base: relative(repo, base), manifest, sha256: sha(join(root, manifest)), files: files.length });
}
writeFileSync(join(root, 'artifact-manifests.json'), JSON.stringify(records, null, 2));
console.log(records.map(one => one.name + ': ' + one.files + ' artifact entries').join('; '));
