// WPS 1.0.0 문서 읽기 · 쓰기 — 공정 목록(GetCapabilities), 입력 설명(DescribeProcess), Execute XML.
// 서버(TASTEGEO 의 JTS: · vec: 공정 또는 GeoServer WPS)에 그대로 보내고, 기하 입력은 WKT · GeoJSON 으로 싣는다.
// 피처 입력(vec:)은 레이어 이름을 받아 서버 자신의 WFS 참조(http://geoserver/wfs)로 싣는다.

export type WpsProcess = { id: string; title: string; abstract: string };
export type WpsInput = { id: string; title: string; kind: 'geometry' | 'features' | 'literal'; dataType: string; min: number; max: number | null };
export type WpsDescription = WpsProcess & { inputs: WpsInput[]; output: 'geometry' | 'features' | 'literal' };

const decode = (text: string) => text
  .replace(/<!\[CDATA\[([\s\S]*?)\]\]>/g, '$1')
  .replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&amp;/g, '&');
const leaf = (xml: string, name: string) => {
  const found = new RegExp(`<(?:[\\w-]+:)?${name}(?:\\s[^>]*)?>([\\s\\S]*?)</(?:[\\w-]+:)?${name}>`).exec(xml);
  return found ? decode(found[1].trim()) : '';
};
const blocks = (xml: string, name: string) => {
  const out: string[] = [];
  const pattern = new RegExp(`<(?:[\\w-]+:)?${name}(?:\\s[^>]*)?>([\\s\\S]*?)</(?:[\\w-]+:)?${name}>`, 'g');
  for (let found = pattern.exec(xml); found; found = pattern.exec(xml)) out.push(found[0]);
  return out;
};
const escape = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** GetCapabilities 의 공정 목록. */
export function parseProcesses(xml: string): WpsProcess[] {
  return blocks(xml, 'Process').map((block) => ({ id: leaf(block, 'Identifier'), title: leaf(block, 'Title'), abstract: leaf(block, 'Abstract') }))
    .filter((process) => process.id);
}

/** DescribeProcess 의 첫 공정: 입력들과 결과 종류. */
export function parseDescription(xml: string): WpsDescription | null {
  const block = blocks(xml, 'ProcessDescription')[0];
  if (!block) return null;
  const inputsBlock = blocks(block, 'DataInputs')[0] ?? '';
  const outputsBlock = blocks(block, 'ProcessOutputs')[0] ?? '';
  const head = block.slice(0, block.search(/<(?:[\w-]+:)?DataInputs[\s>]/) >= 0 ? block.search(/<(?:[\w-]+:)?DataInputs[\s>]/) : block.length);
  const inputs = blocks(inputsBlock, 'Input').map((input): WpsInput => {
    const open = /<(?:[\w-]+:)?Input([^>]*)>/.exec(input)?.[1] ?? '';
    const min = Number(/minOccurs="(\d+)"/.exec(open)?.[1] ?? '1');
    const maxText = /maxOccurs="(\w+)"/.exec(open)?.[1] ?? '1';
    const complex = /<(?:[\w-]+:)?ComplexData[\s/>]/.test(input);
    return {
      id: leaf(input, 'Identifier'),
      title: leaf(input, 'Title'),
      kind: complex ? (/wfs-collection/.test(input) ? 'features' : 'geometry') : 'literal',
      dataType: complex ? '' : leaf(input, 'DataType'),
      min,
      max: maxText === 'unbounded' ? null : Number(maxText),
    };
  });
  return {
    id: leaf(head, 'Identifier'),
    title: leaf(head, 'Title'),
    abstract: leaf(head, 'Abstract'),
    inputs,
    // 복합 출력 중 WKT 를 못 내는 것은 피처 묶음(GeoJSON).
    output: /<(?:[\w-]+:)?ComplexOutput[\s/>]/.test(outputsBlock) ? (/application\/wkt/.test(outputsBlock) || !/ComplexOutput>/.test(outputsBlock) ? 'geometry' : 'features') : 'literal',
  };
}

/** Execute 요청 XML — 결과는 RawDataOutput(WKT 또는 GeoJSON). 비운 선택 입력은 빠진다.
 *  stored 면 서버가 백그라운드에서 돌리고 상태 주소(statusLocation)를 바로 돌려준다(ResponseDocument storeExecuteResponse · status). */
export function executeXml(identifier: string, values: Array<{ input: WpsInput; value: string }>, format: 'wkt' | 'json', stored = false): string {
  const inputs = values.filter(({ value }) => value.trim() !== '').map(({ input, value }) => {
    if (input.kind === 'features') {
      const href = `http://geoserver/wfs?service=WFS&request=GetFeature&typeName=${encodeURIComponent(value.trim())}`;
      return `<wps:Input><ows:Identifier>${escape(input.id)}</ows:Identifier><wps:Reference mimeType="text/xml; subtype=wfs-collection/1.0" xlink:href="${escape(href)}" method="GET"/></wps:Input>`;
    }
    const data = input.kind === 'geometry'
      ? `<wps:ComplexData mimeType="${value.trim().startsWith('{') ? 'application/json' : 'application/wkt'}"><![CDATA[${value.trim().replace(/]]>/g, ']]]]><![CDATA[>')}]]></wps:ComplexData>`
      : `<wps:LiteralData>${escape(value.trim())}</wps:LiteralData>`;
    return `<wps:Input><ows:Identifier>${escape(input.id)}</ows:Identifier><wps:Data>${data}</wps:Data></wps:Input>`;
  }).join('');
  const mime = format === 'json' ? 'application/json' : 'application/wkt';
  return '<?xml version="1.0" encoding="UTF-8"?>'
    + '<wps:Execute version="1.0.0" service="WPS" xmlns:wps="http://www.opengis.net/wps/1.0.0" xmlns:ows="http://www.opengis.net/ows/1.1" xmlns:xlink="http://www.w3.org/1999/xlink">'
    + `<ows:Identifier>${escape(identifier)}</ows:Identifier><wps:DataInputs>${inputs}</wps:DataInputs>`
    + (stored
      ? `<wps:ResponseForm><wps:ResponseDocument storeExecuteResponse="true" status="true"><wps:Output mimeType="${mime}"><ows:Identifier>result</ows:Identifier></wps:Output></wps:ResponseDocument></wps:ResponseForm></wps:Execute>`
      : `<wps:ResponseForm><wps:RawDataOutput mimeType="${mime}"><ows:Identifier>result</ows:Identifier></wps:RawDataOutput></wps:ResponseForm></wps:Execute>`);
}

/** OWS 예외 문서의 설명(ows:ExceptionText), 아니면 그대로. */
export function exceptionText(text: string): string {
  return /ExceptionReport/.test(text) ? leaf(text, 'ExceptionText') || text : text;
}

/** 백그라운드 실행 하나(서버 REST /rest/wps/executions). */
export type WpsExecution = {
  id: string;
  process: string;
  owner: string | null;
  status: 'accepted' | 'running' | 'succeeded' | 'failed' | 'dismissed';
  percent: number;
  message: string | null;
  created: string;
  finished: string | null;
};

export type WpsExecutionStatus = { executionId: string | null; status: WpsExecution['status']; percent: number; result: string | null; message: string | null };

/** ExecuteResponse(상태 문서) 읽기 — 실행 번호(statusLocation 의 executionId), 단계, 진행률, 끝났으면 결과나 실패 까닭. */
export function parseExecutionStatus(xml: string): WpsExecutionStatus {
  const location = decode(/statusLocation="([^"]*)"/.exec(xml)?.[1] ?? '');
  const executionId = /[?&]executionId=([\w-]+)/i.exec(location)?.[1] ?? null;
  const percent = Number(/percentCompleted="(\d+)"/.exec(xml)?.[1] ?? '0');
  if (/<(?:[\w-]+:)?ProcessSucceeded[\s>]/.test(xml)) {
    const data = blocks(xml, 'Data')[0] ?? '';
    const result = leaf(data, 'ComplexData') || leaf(data, 'LiteralData');
    return { executionId, status: 'succeeded', percent: 100, result, message: null };
  }
  if (/<(?:[\w-]+:)?ProcessFailed[\s>]/.test(xml)) return { executionId, status: 'failed', percent: 100, result: null, message: leaf(xml, 'ExceptionText') || null };
  if (/<(?:[\w-]+:)?ProcessStarted[\s>]/.test(xml)) return { executionId, status: 'running', percent, result: null, message: null };
  return { executionId, status: 'accepted', percent: 0, result: null, message: /ExceptionReport/.test(xml) ? exceptionText(xml) : null };
}

/** REST 목록 문서({executions:[…]})를 화면 행으로. 모르는 값은 버린다. */
export function parseExecutions(value: unknown): WpsExecution[] {
  const list = (value as { executions?: unknown } | null)?.executions;
  if (!Array.isArray(list)) return [];
  const statuses: WpsExecution['status'][] = ['accepted', 'running', 'succeeded', 'failed', 'dismissed'];
  return list.flatMap((item) => {
    const one = item as Record<string, unknown>;
    if (typeof one.id !== 'string' || typeof one.process !== 'string' || !statuses.includes(one.status as WpsExecution['status'])) return [];
    return [{
      id: one.id,
      process: one.process,
      owner: typeof one.owner === 'string' ? one.owner : null,
      status: one.status as WpsExecution['status'],
      percent: typeof one.percent === 'number' ? Math.max(0, Math.min(100, one.percent)) : 0,
      message: typeof one.message === 'string' ? one.message : null,
      created: typeof one.created === 'string' ? one.created : '',
      finished: typeof one.finished === 'string' ? one.finished : null,
    }];
  });
}

/** 실행 번호 꼴(서버가 만든 16진수-16진수). */
export function validExecutionId(id: string): boolean {
  return /^[\w-]{1,64}$/.test(id);
}
