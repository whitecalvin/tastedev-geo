import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { PREVIEW_STYLE, SLD_TEMPLATES, escapeXml, guessGeometry, sldProblem, styleEditorHref, styleNameProblem } from '@/lib/tastegeo/sld-editor';

describe('sld editor', () => {
  it('ships four templates that pass the quick check and name the style safely', () => {
    assert.deepEqual(SLD_TEMPLATES.map((one) => one.id), ['point', 'line', 'polygon', 'raster']);
    for (const template of SLD_TEMPLATES) {
      const sld = template.sld('roads<&>');
      assert.equal(sldProblem(sld), null, template.id);
      assert.match(sld, /<Name>roads&lt;&amp;&gt;<\/Name>/);
      assert.equal(guessGeometry(sld), template.id);
    }
  });

  it('checks names and SLD text before sending', () => {
    assert.equal(styleNameProblem('road_line-2'), null);
    assert.ok(styleNameProblem(''));
    assert.ok(styleNameProblem('2road'));
    assert.ok(styleNameProblem('a b'));
    assert.ok(styleNameProblem(PREVIEW_STYLE)?.includes('미리보기'));
    assert.ok(sldProblem('<x/>')?.includes('짧습니다'));
    assert.ok(sldProblem(`<?xml version="1.0"?><Other>${'x'.repeat(50)}</Other>`)?.includes('StyledLayerDescriptor'));
    assert.equal(sldProblem(`<sld:StyledLayerDescriptor xmlns:sld="http://www.opengis.net/sld">${' '.repeat(40)}</sld:StyledLayerDescriptor>`), null);
    assert.equal(escapeXml(`a"'b`), 'a&quot;&apos;b');
  });

  it('links to the editor for workspace, global and new styles', () => {
    assert.equal(styleEditorHref({ workspace: 'sf', name: 'line' }), '/admin/catalog/styles/edit?workspace=sf&name=line');
    assert.equal(styleEditorHref({ name: 'point' }), '/admin/catalog/styles/edit?name=point');
    assert.equal(styleEditorHref({ workspace: 'sf', create: true }), '/admin/catalog/styles/edit?workspace=sf&new=1');
  });
});

describe('sld formatting', () => {
  it('spreads a one-line SLD into indented lines and keeps value elements on one line', async () => {
    const { formatXml, needsFormatting } = await import('@/lib/tastegeo/sld-editor');
    const flat = '<?xml version="1.0" encoding="UTF-8"?><sld:StyledLayerDescriptor xmlns:sld="http://www.opengis.net/sld"><sld:NamedLayer><sld:Name>G001</sld:Name><sld:UserStyle><sld:FeatureTypeStyle><sld:Rule><sld:PolygonSymbolizer><sld:Fill><sld:CssParameter name="fill">#ff0000</sld:CssParameter></sld:Fill></sld:PolygonSymbolizer><sld:Rule2/></sld:Rule></sld:FeatureTypeStyle></sld:UserStyle></sld:NamedLayer></sld:StyledLayerDescriptor>';
    assert.equal(needsFormatting(flat), true);
    const pretty = formatXml(flat);
    assert.equal(needsFormatting(pretty), false);
    const lines = pretty.trimEnd().split('\n');
    assert.equal(lines[0], '<?xml version="1.0" encoding="UTF-8"?>');
    assert.equal(lines[1], '<sld:StyledLayerDescriptor xmlns:sld="http://www.opengis.net/sld">');
    assert.ok(lines.includes('    <sld:Name>G001</sld:Name>'));
    assert.ok(lines.includes('              <sld:CssParameter name="fill">#ff0000</sld:CssParameter>'));
    assert.ok(lines.includes('          <sld:Rule2/>'));
    assert.equal(lines.at(-1), '</sld:StyledLayerDescriptor>');
    // 다시 펴도 같다.
    assert.equal(formatXml(pretty), pretty);
    const cdata = '<a><![CDATA[x < y]]></a>';
    assert.equal(formatXml(cdata), cdata);
  });
});
