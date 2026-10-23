import { readFileSync, writeFileSync } from 'node:fs';
const root = new URL('./', import.meta.url);
function summarize(entries) {
  const results = new Map();
  for (const [file, initial] of entries) {
    let target = initial;
    for (const line of readFileSync(new URL(file, root), 'utf8').split(/\r?\n/)) {
      if (line.includes('Running ')) {
        const m = line.match(/([A-Za-z0-9_]+)-[a-f0-9]+\.exe/);
        if (m) target = m[1] + (line.includes('src\\lib.rs') ? ':lib' : line.includes('src\\main.rs') ? ':main' : line.includes('unittests') ? ':bin' : ':integration');
      }
      const m = line.match(/^test (.+?) \.\.\. (ok|FAILED|ignored)/);
      if (m && target) results.set(target + '/' + m[1], { target, test: m[1], status: m[2], file });
    }
  }
  const all = [...results.values()];
  return { passed: all.filter(x => x.status === 'ok').length, ignored: all.filter(x => x.status === 'ignored').length, failed: all.filter(x => x.status === 'FAILED'), tests: all };
}
const debug = summarize([
  ['debug-final.log'], ['debug-resume.log'],
  ['debug-compat-resume.log', 'tastegeo_compat_tests:lib'],
  ['debug-assemble-resume.log', 'assemble_final_acceptance_bundle:bin'],
  ['debug-http-resume.log', 'http_load_sampler:bin'],
  ['debug-compat-remaining.log'], ['debug-style-resume.log'], ['debug-caps-corrected.log'],
]);
const release = summarize([['release-final-resume.log'], ['release-marker-resume.log'], ['release-caps-corrected.log']]);
writeFileSync(new URL('gates.json', root), JSON.stringify({ debug, release }, null, 2));
console.log(JSON.stringify({ debug: { passed: debug.passed, ignored: debug.ignored, failed: debug.failed.length }, release: { passed: release.passed, ignored: release.ignored, failed: release.failed.length } }));
