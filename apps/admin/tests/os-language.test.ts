import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { detectOsLanguage } from '@/lib/i18n/os-language';
import { resolveLang } from '@/lib/i18n/languages';

describe('operating system language', () => {
  const noFiles = () => { throw new Error('missing'); };
  const noLocale = () => 'en-US';

  it('reads the admin setting, locale variables, Linux locale files and the system locale', () => {
    assert.equal(detectOsLanguage({ TASTEGEO_ADMIN_LANG: 'ja', LANG: 'ko_KR.UTF-8' }, 'linux', noFiles, noLocale), 'ja');
    assert.equal(detectOsLanguage({ LANG: 'ko_KR.UTF-8' }, 'linux', noFiles, noLocale), 'ko');
    assert.equal(detectOsLanguage({ LC_ALL: 'C', LANG: 'de_DE.UTF-8' }, 'linux', noFiles, noLocale), 'de');
    assert.equal(detectOsLanguage({ LANG: 'zh_TW.UTF-8' }, 'linux', noFiles, noLocale), 'zh-hant');
    // A service without LANG reads /etc/locale.conf (quoted values are fine).
    const files = (path: string) => (path === '/etc/locale.conf' ? 'LANG="fi_FI.UTF-8"\n' : '');
    assert.equal(detectOsLanguage({}, 'linux', files, noLocale), 'fi');
    assert.equal(detectOsLanguage({ LANG: 'C.UTF-8' }, 'linux', noFiles, noLocale), null);
    // Windows and macOS use the system locale.
    assert.equal(detectOsLanguage({}, 'win32', noFiles, () => 'ko-KR'), 'ko');
    assert.equal(detectOsLanguage({}, 'darwin', noFiles, () => 'pt-BR'), 'pt');
    assert.equal(detectOsLanguage({}, 'win32', noFiles, () => 'xx-YY'), null);
  });

  it('puts the chosen language first, then the operating system, then the browser', () => {
    assert.equal(resolveLang('en', 'ja', 'ko'), 'en');
    assert.equal(resolveLang(undefined, 'ja', 'ko'), 'ko');
    assert.equal(resolveLang(undefined, 'ja', null), 'ja');
  });
});
