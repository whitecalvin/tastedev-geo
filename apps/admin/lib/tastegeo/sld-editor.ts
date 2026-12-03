import { CATALOG_NAME } from '@/lib/tastegeo/names';
import { k, kf } from '@/lib/i18n/format';
// SLD 스타일 편집기(components/sld-editor.tsx)의 규칙 — 시험이 함께 쓴다. 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.
//
// 미리보기: TASTEGEO 는 WMS SLD_BODY 를 받지 않으므로(GeoServer 는 받는다) 두 서버 모두 같은 길로 간다 —
// 편집 중인 SLD 를 미리보기 레이어의 워크스페이스에 임시 스타일(PREVIEW_STYLE)로 올리고, GetMap · GetLegendGraphic 을
// 그 스타일로 그린 뒤, 화면을 떠나거나 저장하면 지운다. 서버가 SLD 를 올릴 때 검사하므로 오류도 거기서 받는다.

export const PREVIEW_STYLE = 'tastegeo-admin-preview';

export type SldTemplate = { id: 'point' | 'line' | 'polygon' | 'raster'; label: string; sld: (name: string) => string };

const wrap = (name: string, rule: string) => `<?xml version="1.0" encoding="UTF-8"?>
<StyledLayerDescriptor version="1.0.0"
  xmlns="http://www.opengis.net/sld"
  xmlns:ogc="http://www.opengis.net/ogc"
  xmlns:xlink="http://www.w3.org/1999/xlink"
  xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
  xsi:schemaLocation="http://www.opengis.net/sld http://schemas.opengis.net/sld/1.0.0/StyledLayerDescriptor.xsd">
  <NamedLayer>
    <Name>${escapeXml(name)}</Name>
    <UserStyle>
      <Title>${escapeXml(name)}</Title>
      <FeatureTypeStyle>
        <Rule>
${rule}
        </Rule>
      </FeatureTypeStyle>
    </UserStyle>
  </NamedLayer>
</StyledLayerDescriptor>
`;

export const SLD_TEMPLATES: SldTemplate[] = [
  {
    id: 'point', label: k('점'), sld: (name) => wrap(name, `          <PointSymbolizer>
            <Graphic>
              <Mark>
                <WellKnownName>circle</WellKnownName>
                <Fill><CssParameter name="fill">#469BEA</CssParameter></Fill>
                <Stroke><CssParameter name="stroke">#1D4E7A</CssParameter><CssParameter name="stroke-width">1</CssParameter></Stroke>
              </Mark>
              <Size>8</Size>
            </Graphic>
          </PointSymbolizer>`),
  },
  {
    id: 'line', label: k('선'), sld: (name) => wrap(name, `          <LineSymbolizer>
            <Stroke>
              <CssParameter name="stroke">#469BEA</CssParameter>
              <CssParameter name="stroke-width">2</CssParameter>
            </Stroke>
          </LineSymbolizer>`),
  },
  {
    id: 'polygon', label: k('면'), sld: (name) => wrap(name, `          <PolygonSymbolizer>
            <Fill>
              <CssParameter name="fill">#469BEA</CssParameter>
              <CssParameter name="fill-opacity">0.4</CssParameter>
            </Fill>
            <Stroke>
              <CssParameter name="stroke">#1D4E7A</CssParameter>
              <CssParameter name="stroke-width">1</CssParameter>
            </Stroke>
          </PolygonSymbolizer>`),
  },
  {
    id: 'raster', label: k('래스터'), sld: (name) => wrap(name, `          <RasterSymbolizer>
            <Opacity>1.0</Opacity>
          </RasterSymbolizer>`),
  },
];

export function escapeXml(value: string): string {
  return value.replace(/[<>&"']/g, (character) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;', '"': '&quot;', "'": '&apos;' })[character]!);
}

/** 스타일 이름 — 글자 · 숫자 · _ · . · -(첫 글자는 글자나 _). 미리보기용 이름은 쓸 수 없다. */
export function styleNameProblem(value: string): string | null {
  const name = value.trim();
  if (!name) return k('스타일 이름을 넣으세요.');
  if (!CATALOG_NAME.test(name)) return k('스타일 이름은 한글 · 영문 · 숫자 · _ · . · - 만, 첫 글자는 한글 · 영문이나 _ 로.');
  if (name === PREVIEW_STYLE) return kf('{0} 은(는) 미리보기에 쓰는 이름입니다.', PREVIEW_STYLE);
  return null;
}

/** 보내기 전 가벼운 검사(서버가 SLD 를 다시 검사한다). parser 가 있으면 XML 꼴을, 없으면 뿌리 요소만 본다. */
export function sldProblem(text: string, parser?: { parseFromString(source: string, type: 'application/xml'): Document }): string | null {
  const trimmed = text.trim();
  if (trimmed.length < 40) return k('SLD 가 비었거나 너무 짧습니다.');
  if (trimmed.length > 512_000) return k('SLD 가 너무 큽니다(512KB 까지).');
  if (!/<(?:\w+:)?StyledLayerDescriptor\b/.test(trimmed)) return k('SLD 뿌리 요소(StyledLayerDescriptor)가 없습니다.');
  if (parser) {
    const document = parser.parseFromString(trimmed, 'application/xml');
    const error = document.getElementsByTagName('parsererror')[0];
    if (error) {
      const message = (error.textContent ?? '').replace(/\s+/g, ' ').trim();
      const line = message.match(/line (\d+)/i)?.[1] ?? message.match(/(\d+)번째 줄/)?.[1];
      return line ? kf('XML 이 올바르지 않습니다({0}번째 줄): {1}', line, message.slice(0, 160)) : kf('XML 이 올바르지 않습니다: {0}', message.slice(0, 160));
    }
  }
  return null;
}

/** 이 SLD 의 첫 Symbolizer 로 어울리는 템플릿 종류를 짐작한다(미리보기 레이어 고르기 도움). */
export function guessGeometry(text: string): SldTemplate['id'] | null {
  const match = text.match(/<(?:\w+:)?(Point|Line|Polygon|Raster)Symbolizer\b/);
  return match ? (match[1].toLowerCase() as SldTemplate['id']) : null;
}

/** 편집기 주소 — 워크스페이스 스타일(workspace 있음) · 전역 스타일(없음) · 새 스타일. */
export function styleEditorHref(scope: { workspace?: string | null; name?: string | null; create?: boolean }): string {
  const query = new URLSearchParams();
  if (scope.workspace) query.set('workspace', scope.workspace);
  if (scope.name) query.set('name', scope.name);
  if (scope.create) query.set('new', '1');
  return `/admin/catalog/styles/edit?${query}`;
}

/**
 * 줄 맞춤 — 한 줄로 온 SLD(GeoServer 는 줄바꿈 없이 준다)를 요소마다 한 줄 · 두 칸 들여쓰기로 편다.
 * <이름>값</이름> 은 한 줄로 둔다. CDATA 가 있으면 건드리지 않는다(안의 < 를 나눌 수 있으므로).
 */
export function formatXml(xml: string): string {
  if (xml.includes('<![CDATA[')) return xml;
  const tokens = xml.replace(/>\s+</g, '><').trim().split(/(<[^>]+>)/).filter((token) => token.trim() !== '');
  const lines: string[] = [];
  let depth = 0;
  const pad = () => '  '.repeat(Math.max(depth, 0));
  const isOpen = (token: string) => /^<[^!?/][^>]*>$/.test(token) && !token.endsWith('/>');
  for (let index = 0; index < tokens.length; index += 1) {
    const token = tokens[index];
    if (isOpen(token) && tokens[index + 1] && !tokens[index + 1].startsWith('<') && tokens[index + 2]?.startsWith('</')) {
      lines.push(`${pad()}${token}${tokens[index + 1].trim()}${tokens[index + 2]}`);
      index += 2;
    } else if (token.startsWith('</')) {
      depth -= 1;
      lines.push(`${pad()}${token}`);
    } else if (isOpen(token)) {
      lines.push(`${pad()}${token}`);
      depth += 1;
    } else {
      lines.push(`${pad()}${token.startsWith('<') ? token : token.trim()}`);
    }
  }
  return `${lines.join('\n')}\n`;
}

/** 한 줄로 몰린 긴 SLD 인지(열 때 줄 맞춤을 할지). */
export function needsFormatting(xml: string): boolean {
  const body = xml.replace(/^<\?xml[^>]*\?>\s*/, '');
  return body.length > 200 && !body.trim().includes('\n');
}
