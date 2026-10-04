// 화면 글 번역 검사 — 소스의 t('…') · tr('…') · k('…') 첫 인자(한국어 원문)를 모아 25개 언어 카탈로그(lib/i18n/messages)와 맞춘다.
//   node scripts/i18n-check.mjs            요약(빠진 · 남는 · 자리 표시가 다른 번역)
//   node scripts/i18n-check.mjs --strict   하나라도 빠지거나 틀리면 실패(커밋 · 출시 전)
//   node scripts/i18n-check.mjs --keys     열쇠 목록을 lib/i18n/keys.json 에(번역할 때 쓴다)
//   node scripts/i18n-check.mjs --prune    카탈로그에서 소스에 없는 열쇠를 지운다
//   node scripts/i18n-check.mjs --raw      t() 밖에 남은 한국어 화면 글(옮기지 않은 것)을 보인다
import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import ts from 'typescript';

const root = new URL('..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const flags = new Set(process.argv.slice(2));
const SOURCES = ['app', 'components', 'lib'];
const SKIP = [/lib[\\/]i18n[\\/]/, /lib[\\/]tastedev-announcements[\\/]announcements\.cases\.ts$/];
const HANGUL = /[가-힣]/;
const CALLS = new Set(['t', 'tr', 'k', 'kf']);

function files(directory) {
  return readdirSync(directory).flatMap((name) => {
    const path = join(directory, name);
    if (statSync(path).isDirectory()) return files(path);
    return /\.(ts|tsx)$/.test(name) && !name.endsWith('.d.ts') ? [path] : [];
  });
}

const keys = new Map();
const raw = [];
for (const path of SOURCES.flatMap((one) => files(join(root, one)))) {
  const where = relative(root, path);
  if (SKIP.some((pattern) => pattern.test(where))) continue;
  const text = readFileSync(path, 'utf8');
  const source = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true, path.endsWith('.tsx') ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const visit = (node) => {
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && CALLS.has(node.expression.text)) {
      const first = node.arguments[0];
      if (first && (ts.isStringLiteral(first) || ts.isNoSubstitutionTemplateLiteral(first))) {
        const list = keys.get(first.text) ?? [];
        list.push(where);
        keys.set(first.text, list);
        node.arguments.slice(1).forEach(visit);
        return;
      }
    }
    if (flags.has('--raw')) {
      const literal = ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node) || ts.isJsxText(node) || ts.isTemplateExpression(node);
      if (literal && HANGUL.test(node.getText(source))) {
        const parent = node.parent;
        const imported = parent && (ts.isImportDeclaration(parent) || ts.isExportDeclaration(parent));
        if (!imported) raw.push(`${where}:${source.getLineAndCharacterOfPosition(node.getStart()).line + 1}  ${node.getText(source).replace(/\s+/g, ' ').slice(0, 100)}`);
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(source);
}

const placeholders = (value) => [...new Set([...value.matchAll(/\{n?(\d+)(?::|\})/g)].map((match) => match[1]))].sort().join(',');
const sorted = [...keys.keys()].sort((a, b) => a.localeCompare(b, 'ko'));
const messages = join(root, 'lib', 'i18n', 'messages');
let failed = false;
console.log(`열쇠 ${sorted.length}개`);
for (const file of readdirSync(messages).filter((name) => name.endsWith('.json')).sort()) {
  const path = join(messages, file);
  const catalog = JSON.parse(readFileSync(path, 'utf8'));
  const missing = sorted.filter((key) => typeof catalog[key] !== 'string' || !catalog[key].trim());
  const unused = Object.keys(catalog).filter((key) => !keys.has(key));
  const mismatched = sorted.filter((key) => typeof catalog[key] === 'string' && placeholders(catalog[key]) !== placeholders(key));
  if (missing.length || mismatched.length) failed = true;
  console.log(`${file.padEnd(13)} 빠짐 ${String(missing.length).padStart(4)} · 남음 ${String(unused.length).padStart(4)} · 자리 다름 ${mismatched.length}`);
  for (const key of mismatched.slice(0, 5)) console.log(`    자리 다름: ${key} → ${catalog[key]}`);
  if (flags.has('--prune') && unused.length) {
    for (const key of unused) delete catalog[key];
    writeFileSync(path, `${JSON.stringify(catalog, null, 2)}\n`);
  }
}
if (flags.has('--keys')) {
  writeFileSync(join(root, 'lib', 'i18n', 'keys.json'), `${JSON.stringify(sorted, null, 2)}\n`);
  console.log('lib/i18n/keys.json 을 썼습니다.');
}
if (flags.has('--raw')) {
  console.log(`\nt() 밖의 한국어 ${raw.length}곳`);
  for (const line of raw) console.log(line);
}
if (flags.has('--strict') && failed) {
  console.error('번역이 빠졌거나 자리 표시가 다릅니다.');
  process.exit(1);
}
