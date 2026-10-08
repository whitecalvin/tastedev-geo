import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { highlightXml } from '../lib/xml-highlight.ts';

const text = (html: string) => html.replace(/<[^>]+>/g, '').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&');

describe('XML highlight', () => {
  it('colours tags, attributes, values and comments without changing the text', () => {
    const source = '<?xml version="1.0"?>\n<!-- roads -->\n<sld:Rule name="a&b">\n  <CssParameter name=\'stroke\'>#ff0000</CssParameter>\n  <![CDATA[<x>]]>\n</sld:Rule>';
    const html = highlightXml(source);
    assert.equal(text(html), source);
    assert.match(html, /<span class="xml-tag">sld:Rule<\/span>/);
    assert.match(html, /<span class="xml-attr">name<\/span><span class="xml-punct">=<\/span><span class="xml-value">"a&amp;b"<\/span>/);
    assert.match(html, /<span class="xml-comment">&lt;!-- roads --&gt;<\/span>/);
    assert.match(html, /<span class="xml-cdata">&lt;!\[CDATA\[&lt;x&gt;\]\]&gt;<\/span>/);
    assert.match(html, />#ff0000</);
  });

  it('keeps unfinished input intact while typing', () => {
    for (const source of ['<Rule name="a', '<!-- open', '<Rule><Na', 'text < 3 > 2', '<a b="x>y">']) {
      assert.equal(text(highlightXml(source)), source, source);
    }
    assert.doesNotMatch(highlightXml('<script>alert(1)</script>'), /<script>/);
  });
});
