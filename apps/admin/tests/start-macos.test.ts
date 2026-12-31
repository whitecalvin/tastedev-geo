import assert from 'node:assert/strict';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { it } from 'node:test';
import { parseEnv } from 'node:util';
import { verifyPassword } from '@/lib/auth/crypto';
import { prepare } from '../scripts/start-macos.mjs';

it('prepares the first macOS run once and keeps existing settings and data', async () => {
  const root = mkdtempSync(join(tmpdir(), 'tastegeo macos '));
  try {
    const admin = join(root, 'admin root');
    mkdirSync(join(admin, 'scripts'), { recursive: true });
    mkdirSync(join(admin, 'sample-data'));
    writeFileSync(join(admin, 'sample-data', 'global.xml'), '<global/>');
    cpSync(resolve(import.meta.dirname, '../scripts/hash-admin-password.mjs'), join(admin, 'scripts/hash-admin-password.mjs'));
    const state = join(root, 'Application Support', 'TASTEGEO');
    prepare(state, admin);

    const read = (name: string) => readFileSync(join(state, name), 'utf8');
    const web = parseEnv(read('web.env'));
    assert.equal(JSON.parse(read('native.json')).data_dir, join(state, 'data'));
    assert.equal(web.TASTEGEO_BEARER_TOKEN, parseEnv(read('server.env')).GEOSERVER_RS_ADMIN_BEARER_TOKEN);
    assert.equal(web.TASTEGEO_ADMIN_CREDENTIALS_FILE, join(state, 'admin', 'credentials'));
    assert.equal(await verifyPassword(read('setup/initial-admin-password').trim(), web.TASTEGEO_ADMIN_PASSWORD_HASH!), true);
    assert.equal(existsSync(join(state, 'data', 'global.xml')), true);

    const before = ['web.env', 'server.env', 'native.json', 'setup/initial-admin-password'].map(read);
    rmSync(join(state, 'data', 'global.xml'));
    writeFileSync(join(state, 'data', 'mine.txt'), 'mine');
    prepare(state, admin);
    assert.deepEqual(['web.env', 'server.env', 'native.json', 'setup/initial-admin-password'].map(read), before);
    assert.equal(existsSync(join(state, 'data', 'global.xml')), false);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
