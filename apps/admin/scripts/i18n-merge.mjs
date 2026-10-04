// 새 열쇠 번역 넣기 — { "keys": [원문…], "<언어>": [번역…], … } 꼴의 파일을 카탈로그 24개에 넣고 keys.json 차례로 다시 쓴다.
//   node scripts/i18n-merge.mjs <번역.json>    (먼저 node scripts/i18n-check.mjs --keys 로 열쇠 목록을 새로)
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const root = new URL('..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const input = JSON.parse(readFileSync(process.argv[2], 'utf8'));
const keys = JSON.parse(readFileSync(join(root, 'lib', 'i18n', 'keys.json'), 'utf8'));
for (const [lang, values] of Object.entries(input)) {
  if (lang === 'keys') continue;
  if (values.length !== input.keys.length) throw new Error(`${lang}: ${values.length} ≠ ${input.keys.length}`);
  const path = join(root, 'lib', 'i18n', 'messages', `${lang}.json`);
  const catalog = JSON.parse(readFileSync(path, 'utf8'));
  input.keys.forEach((key, index) => { catalog[key] = values[index]; });
  const ordered = {};
  for (const key of keys) if (key in catalog) ordered[key] = catalog[key];
  writeFileSync(path, `${JSON.stringify(ordered, null, 2)}\n`);
}
console.log(`${Object.keys(input).length - 1}개 언어에 ${input.keys.length}개 열쇠를 넣었습니다.`);
