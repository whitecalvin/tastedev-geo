import { readFileSync, writeFileSync, readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import path from 'node:path';
const hash = file => createHash('sha256').update(readFileSync(file)).digest('hex');
const files = execFileSync('git', ['ls-files', '-z'], { encoding: 'utf8' }).split('\0').filter(f => /^(crates\/.*\.(rs|toml)|apps\/admin\/.*\.(ts|tsx|json|mjs)|Cargo\.(toml|lock)|rust-toolchain\.toml)$/.test(f));
files.push('apps/admin/lib/tastegeo/map-query.ts', 'apps/admin/tests/map-query.test.ts');
const source = [...new Set(files)].sort().map(file => ({ file, sha256: hash(file) }));
function list(root, dir = '') {
  return readdirSync(path.join(root, dir), { withFileTypes: true }).flatMap(e => e.isDirectory() ? list(root, path.join(dir, e.name)) : [path.join(dir, e.name).replaceAll('\\', '/')]);
}
const originalRoot='packaging/sample-data';
const isolatedRoot='resources/verification/sample-parity-20261022/data';
const sample=list(originalRoot).map(file=>({ file, original:hash(path.join(originalRoot,file)), isolated:hash(path.join(isolatedRoot,file)) }));
if(sample.some(x=>x.original!==x.isolated)) throw Error('Sample source/copy changed');
const output={ at:new Date().toISOString(), head:execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim(), source, sample, additionalIsolatedFiles:list(isolatedRoot).filter(f=>!sample.some(x=>x.file===f)), executable:{path:'target/release-gate/release/tastegeo-server.exe',sha256:hash('target/release-gate/release/tastegeo-server.exe')} };
writeFileSync('resources/verification/sample-parity-20261022/input-manifest.json',JSON.stringify(output,null,2));
console.log(JSON.stringify({sourceFiles:source.length,samples:sample.length,additionalFiles:output.additionalIsolatedFiles.length}));
