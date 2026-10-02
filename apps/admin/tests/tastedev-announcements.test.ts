// 앱 안 공지 공통 모듈(tastedev-announcements, 기준 원본 tastedev-common/web-announcements)의 시험 — 사례는 공통,
// 등록만 이 앱의 시험 도구(node --test)로 한다(TASTEETL 과 같다).

import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import assert from 'node:assert/strict';
import { test } from 'node:test';

import * as announcements from '@/lib/tastedev-announcements/announcements';
import * as announcementsView from '@/lib/tastedev-announcements/announcements-view';
import { announcementCases } from '@/lib/tastedev-announcements/announcements.cases';

for (const one of announcementCases(announcements, announcementsView)) test(one.name, one.run);

// 공통 공지 원본이 바뀌면 서버 사본(lib/announcements-core.ts)도 갱신하도록 계약 불일치를 곧바로 드러낸다.
test('React 없는 서버 공지 계약이 공통 원본과 같다', () => {
  const shared = readFileSync(resolve('lib/tastedev-announcements/announcements.ts'), 'utf8');
  const server = readFileSync(resolve('lib/announcements-core.ts'), 'utf8');
  const expected = shared.slice(shared.indexOf('export const API_URL'), shared.indexOf('export type BarColors')).replace(/\r/g, '').trim();
  assert.equal(server.slice(server.indexOf('export const API_URL')).replace(/\r/g, '').trim(), expected);
  assert.doesNotMatch(server, /from ["']react["']/);
});
