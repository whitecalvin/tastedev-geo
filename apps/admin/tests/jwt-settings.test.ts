import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { EMPTY_JWT_SETTINGS, formatRoleMap, jwtSettingsDocument, jwtSettingsProblem, parseJwtSettings, parseRoleMap } from '@/lib/tastegeo/jwt-settings';

describe('SSO (JWT) settings', () => {
  it('reads, checks and writes settings', () => {
    const settings = parseJwtSettings({ enabled: true, issuer: 'https://idp.example.com/realms/gis', jwksUri: 'https://idp.example.com/certs', roleMap: { 'gis-admin': 'administrator', bad: 1 } });
    assert.deepEqual(settings.roleMap, { 'gis-admin': 'administrator' });
    assert.equal(settings.userClaim, 'preferred_username');
    assert.equal(jwtSettingsProblem(settings), null);
    assert.notEqual(jwtSettingsProblem({ ...settings, issuer: 'idp' }), null);
    assert.notEqual(jwtSettingsProblem({ ...settings, jwksUri: undefined }), null, 'enabled needs keys');
    assert.notEqual(jwtSettingsProblem({ ...settings, jwksUri: undefined, jwks: '{"x":1}' }), null);
    assert.equal(jwtSettingsProblem({ ...settings, jwksUri: undefined, jwks: '{"keys":[]}' }), null);
    assert.notEqual(jwtSettingsProblem({ ...settings, rolesClaim: 'a b' }), null);
    assert.deepEqual(Object.keys(jwtSettingsDocument({ ...EMPTY_JWT_SETTINGS, issuer: ' https://x.example ', audience: ' ' })).sort(), ['enabled', 'issuer', 'leewaySeconds', 'roleMap', 'rolesClaim', 'userClaim']);
  });

  it('turns role map lines into a map and back', () => {
    assert.deepEqual(parseRoleMap('gis-admin = administrator\n\nbroken\nviewer=reader'), { 'gis-admin': 'administrator', viewer: 'reader' });
    assert.equal(formatRoleMap({ a: 'b' }), 'a = b');
  });
});
