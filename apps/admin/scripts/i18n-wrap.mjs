// 화면 글을 번역 호출로 감싸는 한 번 쓰는 도구(codemod) — 한국어 문자열 · JSX 글 · 템플릿을 t('…', …) 로 바꾸고 번역 함수를 들여온다.
//   node scripts/i18n-wrap.mjs <파일…>   (고친 파일과 손으로 볼 곳을 알린다)
// 규칙:
//   화면 컴포넌트(이름이 대문자인 함수, 'use client' 파일)   const t = useT();
//   서버 컴포넌트(app/ 의 'use client' 아닌 파일)            const t = await getT();  (async 로 바꾼다)
//   API 처리기(request 를 받는 함수, route.ts)               const t = translatorFor(request);
//   'use client' 파일의 컴포넌트 밖 도우미                    tr('…')
//   모듈 맨 위(함수 밖)                                       k('…')  — 그리는 곳에서 t(값) 으로 바꿔야 한다(손으로)
//   console.* · import · 타입 · 객체 열쇠 · 비교 · case 는 건드리지 않는다.
import { readFileSync, writeFileSync } from 'node:fs';
import ts from 'typescript';

const HANGUL = /[가-힣]/;
const quote = (text) => `'${text.replace(/\\/g, '\\\\').replace(/'/g, "\\'").replace(/\n/g, '\\n')}'`;

function functionName(node) {
  if (ts.isFunctionDeclaration(node) && node.name) return node.name.text;
  if ((ts.isArrowFunction(node) || ts.isFunctionExpression(node)) && node.parent) {
    if (ts.isVariableDeclaration(node.parent) && ts.isIdentifier(node.parent.name)) return node.parent.name.text;
    // memo(function X() {}) · forwardRef(...)
    if (ts.isFunctionExpression(node) && node.name) return node.name.text;
  }
  return null;
}

const isFunction = (node) => ts.isFunctionDeclaration(node) || ts.isArrowFunction(node) || ts.isFunctionExpression(node) || ts.isMethodDeclaration(node);

function skip(node) {
  for (let current = node.parent; current; current = current.parent) {
    if (ts.isImportDeclaration(current) || ts.isExportDeclaration(current) || ts.isTypeNode(current) || ts.isCaseClause(current)) return true;
    if (ts.isCallExpression(current)) {
      const callee = current.expression;
      if (ts.isPropertyAccessExpression(callee) && ts.isIdentifier(callee.expression) && callee.expression.text === 'console') return true;
      if (ts.isIdentifier(callee) && ['t', 'tr', 'k'].includes(callee.text) && current.arguments[0] && current.arguments[0].pos <= node.pos && node.end <= current.arguments[0].end) return true;
    }
    if (isFunction(current)) break;
  }
  const parent = node.parent;
  if (!parent) return false;
  if ((ts.isPropertyAssignment(parent) || ts.isPropertyDeclaration(parent) || ts.isMethodDeclaration(parent)) && parent.name === node) return true;
  if (ts.isElementAccessExpression(parent) && parent.argumentExpression === node) return true;
  if (ts.isBinaryExpression(parent) && [ts.SyntaxKind.EqualsEqualsEqualsToken, ts.SyntaxKind.ExclamationEqualsEqualsToken, ts.SyntaxKind.EqualsEqualsToken].includes(parent.operatorToken.kind)) return true;
  if (ts.isLiteralTypeNode(parent)) return true;
  return false;
}

export function wrapFile(path) {
  const text = readFileSync(path, 'utf8');
  const kind = path.endsWith('.tsx') ? ts.ScriptKind.TSX : ts.ScriptKind.TS;
  const source = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true, kind);
  const client = /^\s*['"]use client['"]/.test(text);
  const route = /route\.ts$/.test(path);
  const serverApp = !client && !route && /(^|[\\/])app[\\/]/.test(path);
  const edits = [];
  const needs = new Map(); // function node → 'hook' | 'server' | 'request'
  const notes = [];
  let usesTr = false; let usesK = false; let usesKf = false;

  function translatorFor(node) {
    // 가장 가까운 컴포넌트(이름이 대문자) 또는 요청 처리기를 찾는다.
    let firstFunction = null;
    for (let current = node.parent; current; current = current.parent) {
      if (!isFunction(current)) continue;
      firstFunction ??= current;
      const name = functionName(current);
      if (route && current.parameters.some((one) => ts.isIdentifier(one.name) && /^_?request$/.test(one.name.text))) return { node: current, mode: 'request' };
      if (name && /^[A-Z]/.test(name)) return { node: current, mode: serverApp ? 'server' : 'hook' };
      if (serverApp && name === 'generateMetadata') return { node: current, mode: 'server' };
    }
    if (firstFunction && client) return { node: null, mode: 'tr' };
    if (!firstFunction) return { node: null, mode: 'k' };
    // lib 의 .ts(화면 밖 모듈): 원문을 k() 로 표시만 하고, 그리는 곳에서 t(값) 으로 바꾼다.
    if (process.env.I18N_LIB === '1' && !route) return { node: null, mode: 'k' };
    return { node: null, mode: 'none' };
  }

  function call(node, key, args) {
    const target = translatorFor(node);
    if (target.mode === 'none') { notes.push(`손으로: ${source.getLineAndCharacterOfPosition(node.getStart()).line + 1} ${key.slice(0, 40)}`); return null; }
    if (target.mode === 'k') {
      if (!args.length) { usesK = true; return `k(${quote(key)})`; }
      if (process.env.I18N_LIB !== '1') return null;
      usesKf = true; return `kf(${[quote(key), ...args].join(', ')})`;
    }
    if (target.mode === 'tr') { usesTr = true; return `tr(${[quote(key), ...args].join(', ')})`; }
    needs.set(target.node, target.mode);
    return `t(${[quote(key), ...args].join(', ')})`;
  }

  const visit = (node) => {
    if (ts.isJsxText(node) && HANGUL.test(node.text)) {
      const raw = node.getText(source);
      const core = raw.trim().replace(/\s+/g, ' ');
      const lead = /^\s/.test(raw) && !/^\s*\n/.test(raw) ? ' ' : '';
      const trail = /\s$/.test(raw) && !/\n\s*$/.test(raw) ? ' ' : '';
      const replacement = call(node, core, []);
      if (replacement) edits.push({ start: node.getStart(), end: node.getEnd(), text: `${lead}{${replacement}}${trail}` });
      return;
    }
    if ((ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) && HANGUL.test(node.text) && !skip(node)) {
      const replacement = call(node, node.text, []);
      if (replacement) {
        const inAttribute = node.parent && ts.isJsxAttribute(node.parent);
        edits.push({ start: node.getStart(), end: node.getEnd(), text: inAttribute ? `{${replacement}}` : replacement });
      }
      return;
    }
    if (ts.isTemplateExpression(node) && !skip(node)) {
      const parts = [node.head.text, ...node.templateSpans.map((span) => span.literal.text)];
      if (parts.some((part) => HANGUL.test(part))) {
        let key = node.head.text;
        const args = [];
        node.templateSpans.forEach((span, index) => {
          key += `{${index}}${span.literal.text}`;
          args.push(span.expression.getText(source));
        });
        const replacement = call(node, key, args);
        if (replacement) { edits.push({ start: node.getStart(), end: node.getEnd(), text: replacement }); return; }
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(source);

  // 번역 함수 들여오기(함수 맨 앞).
  for (const [fn, mode] of needs) {
    const declaration = mode === 'hook' ? 'const t = useT();' : mode === 'server' ? 'const t = await getT();' : `const t = translatorFor(${fn.parameters.find((one) => ts.isIdentifier(one.name) && /^_?request$/.test(one.name.text)).name.text});`;
    const already = fn.body && ts.isBlock(fn.body) && fn.body.statements.some((statement) => /\bconst t = /.test(statement.getText(source)));
    if (already) continue;
    if (mode === 'server' && !fn.modifiers?.some((one) => one.kind === ts.SyntaxKind.AsyncKeyword)) {
      edits.push({ start: fn.getStart(), end: fn.getStart(), text: 'async ', order: -1 });
    }
    if (fn.body && ts.isBlock(fn.body)) {
      edits.push({ start: fn.body.getStart() + 1, end: fn.body.getStart() + 1, text: `\n  ${declaration}`, order: -1 });
    } else if (fn.body) {
      edits.push({ start: fn.body.getStart(), end: fn.body.getStart(), text: `{\n  ${declaration}\n  return (`, order: -1 });
      edits.push({ start: fn.body.getEnd(), end: fn.body.getEnd(), text: ');\n}', order: 1 });
    }
  }

  if (!edits.length) return { changed: false, notes };
  const modes = new Set(needs.values());
  const imports = [];
  const clientNames = [modes.has('hook') ? 'useT' : null, usesTr ? 'tr' : null].filter(Boolean);
  if (clientNames.length) imports.push(`import { ${clientNames.join(', ')} } from '@/lib/i18n/client';`);
  const serverNames = [modes.has('server') ? 'getT' : null, modes.has('request') ? 'translatorFor' : null].filter(Boolean);
  if (serverNames.length) imports.push(`import { ${serverNames.join(', ')} } from '@/lib/i18n/server';`);
  if (usesK || usesKf) imports.push(`import { ${[usesK ? 'k' : null, usesKf ? 'kf' : null].filter(Boolean).join(', ')} } from '@/lib/i18n/format';`);

  if (imports.length) {
    const lastImport = [...source.statements].filter(ts.isImportDeclaration).pop();
    const directive = [...source.statements].find((statement) => ts.isExpressionStatement(statement) && ts.isStringLiteral(statement.expression) && statement.expression.text === 'use client');
    const at = lastImport ? lastImport.getEnd() : directive ? directive.getEnd() : 0;
    edits.push({ start: at, end: at, text: at ? `\n${imports.join('\n')}` : `${imports.join('\n')}\n`, order: -2 });
  }
  let output = text;
  for (const edit of edits.sort((a, b) => b.start - a.start || (b.order ?? 0) - (a.order ?? 0))) {
    output = output.slice(0, edit.start) + edit.text + output.slice(edit.end);
  }
  // 정적 metadata 제목 → 요청 언어로 고르는 generateMetadata.
  output = output.replace(/export const metadata: Metadata = \{ title: k\(('(?:[^'\\]|\\.)*')\) \};/, (_whole, key) => {
    if (!/from '@\/lib\/i18n\/server'/.test(output)) output = `import { getT } from '@/lib/i18n/server';\n${output}`;
    return `export async function generateMetadata(): Promise<Metadata> {\n  const t = await getT();\n  return { title: t(${key}) };\n}`;
  });
  if (!/\bk\(/.test(output.replace(/import \{ k \} from '@\/lib\/i18n\/format';\n?/, ''))) output = output.replace(/\nimport \{ k \} from '@\/lib\/i18n\/format';/, '');
  if (/generateMetadata\(\): Promise<Metadata>/.test(output) && !/import \{[^}]*getT[^}]*\} from '@\/lib\/i18n\/server'/.test(output)) {
    output = output.replace(/^(import [^\n]*\n)/, `$1import { getT } from '@/lib/i18n/server';\n`);
  }
  writeFileSync(path, output);
  return { changed: true, notes };
}

for (const path of process.argv.slice(2)) {
  const { changed, notes } = wrapFile(path);
  if (changed || notes.length) console.log(`${changed ? '고침' : '그대로'} ${path}${notes.length ? `\n  ${notes.join('\n  ')}` : ''}`);
}
