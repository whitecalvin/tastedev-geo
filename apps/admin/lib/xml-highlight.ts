// XML(SLD) 구문 강조 — 편집기 뒤에 깔 HTML. 태그 · 속성 이름 · 값 · 주석 · CDATA · 처리 지시를 span 으로 나누고,
// 모든 글자는 HTML 로 이스케이프한다(입력 그대로의 글자 수 · 줄을 지켜 편집 칸과 겹쳐 보이게).

export const XML_TOKEN_CLASSES = {
  tag: 'xml-tag',
  attribute: 'xml-attr',
  value: 'xml-value',
  comment: 'xml-comment',
  cdata: 'xml-cdata',
  punctuation: 'xml-punct',
} as const;

const escape = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const span = (kind: keyof typeof XML_TOKEN_CLASSES, text: string) => (text ? `<span class="${XML_TOKEN_CLASSES[kind]}">${escape(text)}</span>` : '');

/** 태그 안(`<` 다음부터 `>` 까지): 이름, 속성 이름 = "값", 남은 기호. */
function tagBody(body: string): string {
  let out = '';
  const name = /^(\/?)([^\s/>]*)/.exec(body);
  const head = name ? name[0] : '';
  out += span('punctuation', name?.[1] ?? '') + span('tag', name?.[2] ?? '');
  const rest = body.slice(head.length);
  const pattern = /([^\s=/>"']+)(\s*=\s*)("[^"]*"?|'[^']*'?)|(\s+)|([^\s])/g;
  for (let found = pattern.exec(rest); found; found = pattern.exec(rest)) {
    if (found[1] !== undefined) out += span('attribute', found[1]) + span('punctuation', found[2]) + span('value', found[3]);
    else if (found[4] !== undefined) out += escape(found[4]);
    else out += /[/>?=]/.test(found[5]) ? span('punctuation', found[5]) : span('attribute', found[5]);
  }
  return out;
}

/** 편집 중인 XML 을 강조한 HTML. 끝나지 않은 태그 · 주석도 끝까지 같은 색으로 칠한다. */
export function highlightXml(source: string): string {
  let out = '';
  let index = 0;
  while (index < source.length) {
    const open = source.indexOf('<', index);
    if (open < 0) { out += escape(source.slice(index)); break; }
    out += escape(source.slice(index, open));
    const rest = source.slice(open);
    const block = (start: string, end: string, kind: 'comment' | 'cdata') => {
      const close = source.indexOf(end, open + start.length);
      const stop = close < 0 ? source.length : close + end.length;
      out += span(kind, source.slice(open, stop));
      index = stop;
    };
    if (rest.startsWith('<!--')) { block('<!--', '-->', 'comment'); continue; }
    if (rest.startsWith('<![CDATA[')) { block('<![CDATA[', ']]>', 'cdata'); continue; }
    // 태그 끝 `>` — 따옴표 안의 > 는 건너뛴다.
    let cursor = open + 1;
    let quote: string | null = null;
    while (cursor < source.length) {
      const character = source[cursor];
      if (quote) { if (character === quote) quote = null; } else if (character === '"' || character === "'") quote = character; else if (character === '>' || character === '<') break;
      cursor += 1;
    }
    const closed = source[cursor] === '>';
    out += span('punctuation', '<') + tagBody(source.slice(open + 1, cursor)) + (closed ? span('punctuation', '>') : '');
    index = closed ? cursor + 1 : cursor;
  }
  return out;
}
