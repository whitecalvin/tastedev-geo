import {readFile,writeFile,readlink,stat} from 'node:fs/promises';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const root=import.meta.dirname,folder='D:/works/projects/GXSOFT/TASTEDEV/sources/v1.0/tastedev-geo/resources/verification/dev-01/tasks/tastedev-geo';
const original=JSON.parse(await readFile(join(root,'verification-dev-01-tasks-tastedev-geo.manifest.json'),'utf8'));
const checked=JSON.parse(await readFile(join(root,'verification-after-manifest.json'),'utf8'));
const differences=JSON.parse(await readFile(join(root,'verification-differences.json'),'utf8'));
assert(differences.every(d=>original.some(e=>e.path===d.path&&e.type==='link')),'unresolved regular-file difference');
assert.equal(checked.filter(e=>e.type==='file').length,original.filter(e=>e.type==='file').length);
const normalize=s=>s.replace(/^\\\?\\/,'').replaceAll('/','\\').toLowerCase();
const links=original.filter(e=>e.type==='link');for(const link of links){assert.equal(normalize(await readlink(join(folder,link.path))),normalize(link.target[0]));assert((await stat(join(folder,link.path,'next/package.json'))).isFile());}
const manifestHash=createHash('sha256').update(await readFile(join(root,'verification-after-manifest.json'))).digest('hex');
const result={source:'D:/works/projects/GXSOFT/TASTEDEV/resources/verification/dev-01/tasks/tastedev-geo',destination:folder,status:'MOVED_HASH_LINK_VERIFIED',entries:original.length,files:checked.filter(e=>e.type==='file').length,links:links.length,afterManifestSha256:manifestHash,linkRestoration:'restored-links.json',dependencyRestoration:'same-volume directory rename restored original apps/admin/node_modules; no dependency bytes edited',at:new Date().toISOString()};
const moves=JSON.parse(await readFile(join(root,'migration.json'),'utf8'));moves.push(result);await writeFile(join(root,'migration.json'),JSON.stringify(moves,null,2));await writeFile(join(root,'final-verification.json'),JSON.stringify(result,null,2));console.log('Final migration PASS',result.files,'file hashes,',result.links,'original junctions');
