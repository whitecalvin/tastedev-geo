import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createHash } from 'node:crypto';
const root = resolve(import.meta.dirname, '../../..');
const bytes = readFileSync(resolve(root, 'crates/tastegeo-server/src/lib.rs'));
const source = bytes.toString('utf8').replaceAll('\r\n', '\n');
const start = source.indexOf('pub fn router('), end = source.indexOf('\n}\n', start);
if (start < 0 || end < 0) throw Error('Native router boundary not found');
const router = source.slice(start, end), routes = [];
for (const match of router.matchAll(/\.route\(\s*"([^"]+)"\s*,/g)) {
  const path = match[1];
  if (!path.startsWith('/rest') && !path.startsWith('/gwc/rest')) continue;
  let depth = 1, cut = match.index + '.route('.length;
  for (; cut < router.length && depth; cut++) { if (router[cut] === '(') depth++; else if (router[cut] === ')') depth--; }
  if (depth) throw Error('Unbalanced route: ' + path);
  const body = router.slice(match.index, cut);
  const methods = [...new Set([...body.matchAll(/\b(get|post|put|delete|patch|head|options)\s*\(/g)].map(one => one[1].toUpperCase()))];
  if (!methods.length) throw Error('No method: ' + path);
  const group = path.startsWith('/gwc/rest') || path.includes('/tilepackages') ? '타일'
    : path.startsWith('/rest/security') || path.startsWith('/rest/urlchecks') ? '보안'
    : path.startsWith('/rest/services') ? '서비스'
    : path.startsWith('/rest/workspaces') || /^\/rest\/(namespaces|styles|layergroups|layers)/.test(path) ? '카탈로그'
    : path.startsWith('/rest/wps') || path === '/rest/print' ? '작업'
    : '시스템';
  routes.push({ path, methods, group });
}
if (routes.length < 100 || new Set(routes.map(one => one.path)).size !== routes.length) throw Error('Incomplete or duplicate REST reference');
const data = { source: 'crates/tastegeo-server/src/lib.rs::router', sourceSha256: createHash('sha256').update(bytes).digest('hex'), routes };
const target = resolve(root, 'apps/admin/lib/help/rest-routes.json');
if (process.argv.includes('--check')) {
  if (readFileSync(target, 'utf8') !== JSON.stringify(data, null, 2) + '\n') throw Error('REST reference is stale; run generate-rest-reference.mjs');
  console.log(`REST reference matches ${routes.length} native routes`);
} else { writeFileSync(target, JSON.stringify(data, null, 2) + '\n'); console.log(`Generated ${routes.length} native REST routes`); }
