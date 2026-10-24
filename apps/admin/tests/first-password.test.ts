import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { firstPasswordHint } from '@/lib/auth/first-password';

describe('first password hint', () => {
  const notChanged = () => null;
  it('shows the command for the server operating system while the first password is in use', () => {
    assert.deepEqual(firstPasswordHint({ TASTEGEO_ADMIN_CREDENTIALS_FILE: '/var/lib/tastegeo/admin/credentials' }, 'linux', notChanged), {
      username: 'admin', platform: 'linux', shell: 'sh', command: 'sudo cat /var/lib/tastegeo/setup/initial-admin-password',
    });
    assert.deepEqual(firstPasswordHint({ TASTEGEO_ADMIN_CREDENTIALS_FILE: String.raw`C:\ProgramData\tastegeo\state\admin-credentials`, TASTEGEO_ADMIN_USERNAME: 'geo' }, 'win32', notChanged), {
      username: 'geo', platform: 'windows', shell: 'powershell', command: String.raw`Get-Content "C:\ProgramData\tastegeo\setup\initial-admin-password"`,
    });
    assert.equal(firstPasswordHint({ TASTEGEO_ADMIN_CREDENTIALS_FILE: '/Library/Application Support/TASTEGEO/state/admin-credentials' }, 'darwin', notChanged)?.platform, 'macos');
  });

  it('hides once the password changed or outside an installed package', () => {
    assert.equal(firstPasswordHint({ TASTEGEO_ADMIN_CREDENTIALS_FILE: '/var/lib/tastegeo/admin/credentials' }, 'linux', () => 'pbkdf2-sha256$x'), null);
    assert.equal(firstPasswordHint({}, 'linux', notChanged), null);
  });
});
