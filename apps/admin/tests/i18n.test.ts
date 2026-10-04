import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, it } from 'node:test';
import { createTranslator, formatMessage, placeholders } from '@/lib/i18n/format';
import { LANG_CODES, matchAcceptLanguage, matchTag, resolveLang } from '@/lib/i18n/languages';

describe('screen languages', () => {
  it('has the same 25 languages as TASTEFILES and a catalog for each translation', () => {
    assert.equal(LANG_CODES.length, 25);
    const files = readdirSync(join(import.meta.dirname, '..', 'lib', 'i18n', 'messages')).map((name) => name.replace('.json', '')).sort();
    assert.deepEqual(files, LANG_CODES.filter((code) => code !== 'ko').sort());
    for (const file of files) assert.equal(typeof JSON.parse(readFileSync(join(import.meta.dirname, '..', 'lib', 'i18n', 'messages', `${file}.json`), 'utf8')), 'object');
  });

  it('picks the language from the cookie, then the browser', () => {
    assert.equal(matchTag('zh-TW'), 'zh-hant');
    assert.equal(matchTag('zh-Hant-HK'), 'zh-hant');
    assert.equal(matchTag('zh-CN'), 'zh');
    assert.equal(matchTag('nn-NO'), 'nb');
    assert.equal(matchTag('pt-PT'), 'pt');
    assert.equal(matchTag('xx'), null);
    assert.equal(matchAcceptLanguage('fr-CH, fr;q=0.9, en;q=0.8'), 'fr');
    assert.equal(matchAcceptLanguage('xx, de;q=0.5'), 'de');
    assert.equal(matchAcceptLanguage('xx'), 'en');
    assert.equal(matchAcceptLanguage(''), 'ko');
    assert.equal(resolveLang('ja', 'de'), 'ja');
    assert.equal(resolveLang('auto', 'de'), 'de');
  });

  it('fills placeholders and plural forms, falling back to the Korean source', () => {
    const t = createTranslator('en', { '레이어 {0}개': '{n0:{0} layer|{0} layers}', '저장했습니다.': 'Saved.' });
    assert.equal(t('저장했습니다.'), 'Saved.');
    assert.equal(t('레이어 {0}개', 1), '1 layer');
    assert.equal(t('레이어 {0}개', 1200), '1,200 layers');
    assert.equal(t('번역 없음 {0}', 'x'), '번역 없음 x');
    assert.equal(createTranslator('ko', null)('레이어 {0}개', 3), '레이어 3개');
    // 러시아어: one | few | many | other
    const ru = '{n0:{0} слой|{0} слоя|{0} слоёв|{0} слоя}';
    assert.equal(formatMessage(ru, [1], 'ru'), '1 слой');
    assert.equal(formatMessage(ru, [3], 'ru'), '3 слоя');
    assert.equal(formatMessage(ru, [5], 'ru'), '5 слоёв');
    assert.deepEqual(placeholders('{n0:{0} a|{0} b} {1}'), ['0', '1']);
    assert.deepEqual(placeholders('레이어 {0}개 · {1}'), ['0', '1']);
  });
});
