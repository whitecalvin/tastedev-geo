// CSW 2.0.2 화면 — GetRecords 질의를 만들고 Dublin Core 레코드를 읽는다. node 모듈 없음.

export type CswRecord = { id: string; title: string; abstract: string; subjects: string[]; references: Array<{ scheme: string; url: string }>; bounds: [number, number, number, number] | null; modified: string | null };
export type CswPage = { matched: number; records: CswRecord[] };

export const CSW_PAGE = 20;

const decode = (text: string) => text
  .replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&amp;/g, '&').trim();

/** 이름이 같은 요소의 속성과 내용(접두어 무시). */
function elements(xml: string, name: string): Array<{ attributes: string; text: string }> {
  return [...xml.matchAll(new RegExp(`<(?:[\\w-]+:)?${name}(\\s[^>]*)?>([\\s\\S]*?)</(?:[\\w-]+:)?${name}>`, 'g'))]
    .map((found) => ({ attributes: found[1] ?? '', text: found[2] }));
}
const texts = (xml: string, name: string) => elements(xml, name).map((one) => decode(one.text)).filter(Boolean);

/** 검색어가 든 레코드를 찾는 GetRecords 질의(start 는 1부터). 검색어는 글자 그대로 찾는다. */
export function cswQuery(search: string, start: number): URLSearchParams {
  const query = new URLSearchParams({
    service: 'CSW', version: '2.0.2', request: 'GetRecords', typeNames: 'csw:Record', resultType: 'results',
    ElementSetName: 'full', startPosition: String(start), maxRecords: String(CSW_PAGE),
  });
  const word = search.trim();
  if (word) {
    query.set('constraintLanguage', 'CQL_TEXT');
    query.set('constraint_language_version', '1.1.0');
    query.set('constraint', `csw:AnyText LIKE '%${word.replace(/[\\%_]/g, '\\$&').replace(/'/g, "''")}%'`);
  }
  return query;
}

/** GetRecords 응답. 레코드 목록이 아니면(예외 문서 등) null. */
export function parseCswPage(xml: string): CswPage | null {
  const matched = /numberOfRecordsMatched="(\d+)"/.exec(xml)?.[1];
  if (matched === undefined) return null;
  const records = elements(xml, 'Record').map(({ text }): CswRecord => {
    const lower = (texts(text, 'LowerCorner')[0] ?? '').split(/\s+/).map(Number);
    const upper = (texts(text, 'UpperCorner')[0] ?? '').split(/\s+/).map(Number);
    // EPSG:4326 의 URN 은 위도가 먼저다. 화면에는 서 · 남 · 동 · 북으로 쓴다.
    const bounds = [lower[1], lower[0], upper[1], upper[0]];
    const id = texts(text, 'identifier')[0] ?? '';
    return {
      id, title: texts(text, 'title')[0] ?? id,
      abstract: texts(text, 'abstract')[0] ?? texts(text, 'description')[0] ?? '',
      subjects: texts(text, 'subject'),
      references: elements(text, 'references').map((one) => ({ scheme: decode(/scheme="([^"]*)"/.exec(one.attributes)?.[1] ?? ''), url: decode(one.text) })),
      bounds: bounds.every(Number.isFinite) ? bounds as CswRecord['bounds'] : null,
      modified: texts(text, 'modified')[0] ?? null,
    };
  });
  return { matched: Number(matched), records };
}

/** 기능 문서(GetCapabilities)에 적힌 GetRecords 주소. */
export function cswAddress(capabilities: string): string | null {
  const operation = elements(capabilities, 'Operation').find((one) => /name="GetRecords"/.test(one.attributes));
  const href = /<(?:[\w-]+:)?Get\s[^>]*href="([^"]+)"/.exec(operation?.text ?? '')?.[1];
  return href ? decode(href) : null;
}
